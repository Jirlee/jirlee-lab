//! Keys and screens through the X server.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use std::{fmt, thread};

use jirlee_core::dictation::TalkKey;
use x11rb::connection::Connection;
use x11rb::errors::ReplyError;
use x11rb::protocol::Event;
use x11rb::protocol::randr::ConnectionExt as _;
use x11rb::protocol::xinput::{self, ConnectionExt as _, XIEventMask};
use x11rb::protocol::xproto::{self, ConnectionExt as _, CreateWindowAux, GrabMode, KeyButMask, Keycode, Keysym, ModMask, Window, WindowClass};
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;

use crate::{Error, Key, Result};

const ESCAPE: Keysym = 0xff1b;
const PRINT: Keysym = 0xff61;
const SHIFT: Keysym = 0xffe1;
const INSERT: Keysym = 0xff63;

/// How long a paste waits for the user to let go of the keys.
const PATIENCE: Duration = Duration::from_secs(3);

fn keysym(key: TalkKey) -> Keysym {
    match key {
        TalkKey::RightCtrl => 0xffe4,
        TalkKey::Menu => 0xff67,
        TalkKey::Pause => 0xff13,
        TalkKey::ScrollLock => 0xff14,
        TalkKey::F8 => 0xffc5,
        TalkKey::F9 => 0xffc6,
    }
}

/// Right Ctrl still has to work in shortcuts, so other windows keep seeing it. The other talk keys do
/// nothing but talk.
fn is_taken(key: TalkKey) -> bool {
    key != TalkKey::RightCtrl
}

/// The keyboard of an X11 desktop.
pub struct Keyboard {
    connection: Arc<RustConnection>,
    root: Window,
    codes: Arc<Mutex<Codes>>,
    curtains: Arc<Mutex<Vec<Curtain>>>,
}

/// An empty window inside one of ours. While it is open, the X server shows nothing of what is painted below
/// it. A program for screenshots is ready about 50 milliseconds after the Print key, and painting the words
/// away can take longer than that; this takes one request. A compositor still needs a moment to follow, so on a
/// slow one a screenshot can win.
#[derive(Clone, Copy, Debug)]
struct Curtain {
    around: Window,
    window: Window,
}

/// Where the keys are on this keyboard. A key that it does not have is `None`.
#[derive(Debug)]
struct Codes {
    key: TalkKey,
    talk: Option<Keycode>,
    escape: Option<Keycode>,
    escape_taken: bool,
    print: Option<Keycode>,
}

impl fmt::Debug for Keyboard {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Keyboard").field("codes", &self.codes).finish_non_exhaustive()
    }
}

impl Keyboard {
    pub fn watch(key: TalkKey, heard: impl Fn(Key) + Send + 'static) -> Result<Keyboard> {
        let (connection, root) = connect()?;
        // raw events of version 2.1 and later also arrive while another window has taken the keyboard
        connection.xinput_xi_query_version(2, 2)?.reply()?;
        let mask = xinput::EventMask { deviceid: xinput::Device::ALL_MASTER.into(), mask: vec![XIEventMask::RAW_KEY_PRESS | XIEventMask::RAW_KEY_RELEASE] };
        connection.xinput_xi_select_events(root, &[mask])?.check()?;
        let (talk, escape, print) = (find(&connection, keysym(key))?, find(&connection, ESCAPE)?, find(&connection, PRINT)?);
        let codes = Codes { key, talk, escape, escape_taken: false, print };
        let keyboard = Keyboard { connection: Arc::new(connection), root, codes: Arc::new(Mutex::new(codes)), curtains: Arc::default() };
        keyboard.set_talk_key(key)?;

        let (connection, codes, curtains) = (Arc::clone(&keyboard.connection), Arc::clone(&keyboard.codes), Arc::clone(&keyboard.curtains));
        let heard = move |connection: &RustConnection, key| {
            if key == Key::Print
                && let Err(e) = draw(connection, &lock(&curtains), true)
            {
                eprintln!("jirlee-lab: {e}");
            }
            heard(key);
        };
        thread::Builder::new().name("keys".into()).spawn(move || listen(&connection, root, &codes, &heard))?;
        Ok(keyboard)
    }

    pub fn set_talk_key(&self, key: TalkKey) -> Result<()> {
        let mut codes = lock(&self.codes);
        let new = find(&self.connection, keysym(key))?;
        move_grab(&self.connection, self.root, codes.talk.filter(|_| is_taken(codes.key)), new.filter(|_| is_taken(key)))?;
        (codes.key, codes.talk) = (key, new);
        Ok(())
    }

    pub fn take_escape(&self, take: bool) -> Result<()> {
        let mut codes = lock(&self.codes);
        let Some(escape) = codes.escape.filter(|_| codes.escape_taken != take) else { return Ok(()) };
        move_grab(&self.connection, self.root, (!take).then_some(escape), take.then_some(escape))?;
        codes.escape_taken = take;
        Ok(())
    }

    /// Gets a curtain ready for each of these windows, and for no others.
    pub fn hang_curtains(&self, windows: &[Window]) -> Result<()> {
        let mut curtains = lock(&self.curtains);
        for old in curtains.extract_if(.., |c| !windows.contains(&c.around)) {
            self.connection.destroy_window(old.window)?;
        }
        for &around in windows {
            if curtains.iter().any(|c| c.around == around) {
                continue;
            }
            let window = self.connection.generate_id().map_err(|e| Error::Display(e.to_string()))?;
            // as large as a window can be: what sticks out is not seen
            let (size, like_the_other) = (i16::MAX.cast_unsigned(), 0);
            let look = CreateWindowAux::new().background_pixel(0).border_pixel(0);
            self.connection.create_window(like_the_other, window, around, 0, 0, size, size, 0, WindowClass::INPUT_OUTPUT, like_the_other.into(), &look)?;
            curtains.push(Curtain { around, window });
        }
        self.connection.flush()?;
        Ok(())
    }

    pub fn open_curtains(&self) -> Result<()> {
        draw(&self.connection, &lock(&self.curtains), false)?;
        // the answer comes when they are open, and what is painted from now on arrives
        self.connection.get_input_focus()?.reply()?;
        Ok(())
    }

    /// Waits until no key is held that would turn the paste into something else. While the talk key is
    /// held somebody speaks, and that may take as long as it likes.
    pub fn wait_until_free(&self) -> Result<()> {
        let mut start = Instant::now();
        loop {
            if self.is_talking()? {
                start = Instant::now();
            } else if !self.has_modifier()? {
                return Ok(());
            } else if start.elapsed() > PATIENCE {
                return Err(Error::KeyHeld);
            }
            thread::sleep(Duration::from_millis(10));
        }
    }

    pub fn paste(&self) -> Result<()> {
        let (Some(shift), Some(insert)) = (find(&self.connection, SHIFT)?, find(&self.connection, INSERT)?) else {
            return Err(Error::Display("the keyboard has no Shift or no Insert".into()));
        };
        for (kind, code) in
            [(xproto::KEY_PRESS_EVENT, shift), (xproto::KEY_PRESS_EVENT, insert), (xproto::KEY_RELEASE_EVENT, insert), (xproto::KEY_RELEASE_EVENT, shift)]
        {
            self.connection.xtest_fake_input(kind, code, x11rb::CURRENT_TIME, x11rb::NONE, 0, 0, 0)?;
        }
        self.connection.flush()?;
        Ok(())
    }

    fn has_modifier(&self) -> Result<bool> {
        let modifiers = KeyButMask::SHIFT | KeyButMask::CONTROL | KeyButMask::MOD1 | KeyButMask::MOD4 | KeyButMask::MOD5;
        Ok(u16::from(self.connection.query_pointer(self.root)?.reply()?.mask) & u16::from(modifiers) != 0)
    }

    fn is_talking(&self) -> Result<bool> {
        let talk = lock(&self.codes).talk.map_or(0, usize::from);
        let held = self.connection.query_keymap()?.reply()?.keys;
        Ok(held[talk / 8] & (1 << (talk % 8)) != 0)
    }
}

/// Draws the curtains over the windows, or away from them.
fn draw(connection: &RustConnection, curtains: &[Curtain], over: bool) -> Result<()> {
    for curtain in curtains {
        if over {
            connection.map_window(curtain.window)?;
        } else {
            connection.unmap_window(curtain.window)?;
        }
    }
    connection.flush()?;
    Ok(())
}

/// Gives one key back to the other windows and keeps another one from them. When some program already has
/// that one, both see it, which is no reason to stop working.
fn move_grab(connection: &RustConnection, root: Window, old: Option<Keycode>, new: Option<Keycode>) -> Result<()> {
    if let Some(old) = old {
        connection.ungrab_key(old, root, ModMask::ANY)?;
    }
    if let Some(new) = new {
        let request = connection.grab_key(false, root, ModMask::ANY, new, GrabMode::ASYNC, GrabMode::ASYNC)?;
        if let Err(e @ ReplyError::ConnectionError(_)) = request.check() {
            return Err(e.into());
        }
    }
    connection.flush()?;
    Ok(())
}

/// Finds the keys again after another keyboard was plugged in or its layout has changed.
fn follow_layout(connection: &RustConnection, root: Window, codes: &mut Codes) -> Result<()> {
    let (talk, escape, print) = (find(connection, keysym(codes.key))?, find(connection, ESCAPE)?, find(connection, PRINT)?);
    if talk != codes.talk && is_taken(codes.key) {
        move_grab(connection, root, codes.talk, talk)?;
    }
    if escape != codes.escape && codes.escape_taken {
        move_grab(connection, root, codes.escape, escape)?;
    }
    (codes.talk, codes.escape, codes.print) = (talk, escape, print);
    Ok(())
}

/// Reports keys until the X server is gone.
fn listen(connection: &RustConnection, root: Window, codes: &Mutex<Codes>, heard: &impl Fn(&RustConnection, Key)) {
    while let Ok(event) = connection.wait_for_event() {
        let is = |code: Option<Keycode>, detail: u32| code.is_some_and(|c| u32::from(c) == detail);
        let key = match event {
            Event::XinputRawKeyPress(e) => {
                let codes = lock(codes);
                match e.detail {
                    d if is(codes.talk, d) => Key::TalkDown,
                    d if is(codes.escape, d) => Key::Escape,
                    d if is(codes.print, d) => Key::Print,
                    _ => Key::Other,
                }
            }
            Event::XinputRawKeyRelease(e) if is(lock(codes).talk, e.detail) => Key::TalkUp,
            Event::MappingNotify(_) => {
                if let Err(e) = follow_layout(connection, root, &mut lock(codes)) {
                    eprintln!("jirlee-lab: {e}");
                }
                continue;
            }
            _ => continue,
        };
        heard(connection, key);
    }
}

/// A part of the desktop shown by one monitor, in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Screen {
    /// The left edge.
    pub x: i32,
    /// The top edge.
    pub y: i32,
    /// From left to right.
    pub width: u32,
    /// From top to bottom.
    pub height: u32,
}

impl Screen {
    /// The monitor the mouse pointer is on.
    pub fn under_pointer() -> Result<Screen> {
        let (connection, root) = connect()?;
        let pointer = connection.query_pointer(root)?.reply()?;
        let monitors = connection.randr_get_monitors(root, true)?.reply()?.monitors;
        let screens = monitors.iter().map(|m| Screen { x: m.x.into(), y: m.y.into(), width: m.width.into(), height: m.height.into() });
        let (x, y) = (i32::from(pointer.root_x), i32::from(pointer.root_y));
        let screens: Vec<Screen> = screens.collect();
        let found = screens.iter().find(|s| s.contains(x, y)).or(screens.first());
        found.copied().ok_or_else(|| Error::Display("there is no monitor".into()))
    }

    fn contains(&self, x: i32, y: i32) -> bool {
        (self.x..self.x + self.width.cast_signed()).contains(&x) && (self.y..self.y + self.height.cast_signed()).contains(&y)
    }
}

/// Whether windows can be see-through. Without a compositor what should be is black.
pub fn has_compositor() -> bool {
    let look = || -> Result<bool> {
        let (connection, _) = connect()?;
        let atom = connection.intern_atom(false, b"_NET_WM_CM_S0")?.reply()?.atom;
        Ok(connection.get_selection_owner(atom)?.reply()?.owner != x11rb::NONE)
    };
    look().unwrap_or(false)
}

pub(crate) fn connect() -> Result<(RustConnection, Window)> {
    let (connection, screen) = x11rb::connect(None)?;
    let root = connection.setup().roots[screen].root;
    Ok((connection, root))
}

/// The key that writes this symbol without any modifier.
fn find(connection: &RustConnection, symbol: Keysym) -> Result<Option<Keycode>> {
    let (first, last) = (connection.setup().min_keycode, connection.setup().max_keycode);
    let map = connection.get_keyboard_mapping(first, last - first + 1)?.reply()?;
    let keys = map.keysyms.chunks(map.keysyms_per_keycode.max(1).into());
    Ok((first..=last).zip(keys).find(|(_, symbols)| symbols.first() == Some(&symbol)).map(|(code, _)| code))
}

fn lock<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_screen_ends_where_the_next_one_begins() {
        let right = Screen { x: 1920, y: 0, width: 1280, height: 1024 };
        assert!(right.contains(1920, 0) && right.contains(3199, 1023));
        assert!(!right.contains(1919, 0) && !right.contains(3200, 0) && !right.contains(1920, 1024));
    }
}
