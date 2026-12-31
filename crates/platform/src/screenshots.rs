//! Notices the programs that take pictures of the screen.
//!
//! No program on Linux can forbid a screenshot: X11 lets everybody read the whole screen, and Wayland has no
//! word for it. What an app can do is to have nothing on the screen when one is taken. The Print key comes from
//! the [`Keyboard`](crate::Keyboard); here are the programs that have a window of their own.

use std::thread;

use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{Atom, AtomEnum, ChangeWindowAttributesAux, ConnectionExt as _, EventMask, Window};
use x11rb::rust_connection::RustConnection;

use crate::{Result, is_wayland, x11};

/// The class of their windows, in small letters.
const PROGRAMS: [&str; 14] = [
    "xfce4-screenshooter",
    "gnome-screenshot",
    "org.gnome.screenshot",
    "mate-screenshot",
    "spectacle",
    "org.kde.spectacle",
    "flameshot",
    "ksnip",
    "shutter",
    "obs",
    "simplescreenrecorder",
    "vokoscreenng",
    "kazam",
    "peek",
];

/// Calls `changed` on another thread whenever the first of these programs opens a window, and when the last one
/// is closed. On Wayland no window may see another one, so nothing is ever noticed there.
pub fn watch(changed: impl Fn(bool) + Send + 'static) -> Result<()> {
    if is_wayland() {
        return Ok(());
    }
    let (connection, root) = x11::connect()?;
    let windows = connection.intern_atom(false, b"_NET_CLIENT_LIST")?.reply()?.atom;
    connection.change_window_attributes(root, &ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE))?.check()?;
    thread::Builder::new().name("screenshots".into()).spawn(move || {
        let mut open = false;
        let mut look = || {
            let now = is_any_open(&connection, root, windows);
            if now != open {
                open = now;
                changed(now);
            }
        };
        look();
        while let Ok(event) = connection.wait_for_event() {
            if matches!(event, Event::PropertyNotify(e) if e.atom == windows) {
                look();
            }
        }
    })?;
    Ok(())
}

fn is_any_open(connection: &RustConnection, root: Window, windows: Atom) -> bool {
    let read = |window, property, kind: AtomEnum| connection.get_property(false, window, property, kind, 0, 4096).ok()?.reply().ok();
    let list = read(root, windows, AtomEnum::WINDOW);
    let list: Vec<Window> = list.as_ref().and_then(|l| l.value32()).into_iter().flatten().collect();
    // one that has just closed has no class any more
    list.into_iter().filter_map(|window| read(window, AtomEnum::WM_CLASS.into(), AtomEnum::STRING)).any(|class| is_one(&class.value))
}

/// Whether one of the two names in `WM_CLASS` is known. Each ends with a zero.
fn is_one(class: &[u8]) -> bool {
    class.split(|byte| *byte == 0).any(|name| PROGRAMS.iter().any(|program| program.as_bytes().eq_ignore_ascii_case(name)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_are_known_by_either_name() {
        assert!(is_one(b"xfce4-screenshooter\0Xfce4-screenshooter\0"));
        assert!(is_one(b"main\0OBS\0"));
        assert!(!is_one(b"jirlee-lab\0jirlee-lab\0"));
        assert!(!is_one(b"observer\0Observer\0") && !is_one(b""));
    }
}
