//! Keys on Wayland, through the desktop portals of GNOME, KDE and others.
//!
//! No program may watch the keyboard there. The desktop itself reports the talk key after asking the
//! user once, and types the paste shortcut after asking once more.

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use std::{fmt, fs, thread};

use ashpd::desktop::global_shortcuts::{GlobalShortcuts, NewShortcut};
use ashpd::desktop::remote_desktop::{DeviceType, KeyState, RemoteDesktop, SelectDevicesOptions};
use ashpd::desktop::{PersistMode, ResponseError, Session};
use futures::{StreamExt as _, executor, stream};
use jirlee_core::dictation::TalkKey;
use jirlee_core::paths;

use crate::{APP_ID, Error, Key, Result};

const SHIFT: i32 = 0xffe1;
const INSERT: i32 = 0xff63;

/// The key to propose, in the notation of the portals. They know no modifier alone, such as Right Ctrl.
fn trigger(key: TalkKey) -> &'static str {
    match key {
        TalkKey::RightCtrl => "CTRL+ALT+space",
        TalkKey::Menu => "Menu",
        TalkKey::Pause => "Pause",
        TalkKey::ScrollLock => "Scroll_Lock",
        TalkKey::F8 => "F8",
        TalkKey::F9 => "F9",
    }
}

/// The keyboard of a Wayland desktop.
pub struct Keyboard {
    talk: Arc<TalkKeyState>,
    typist: Mutex<Hired>,
}

/// What the desktop has told about the talk key.
#[derive(Default)]
struct TalkKeyState {
    held: AtomicBool,
    /// Not every desktop says when a key is let go. Then nobody should wait for it.
    is_told: AtomicBool,
}

/// Whether the user lets this program type.
#[derive(Default)]
enum Hired {
    #[default]
    NotAsked,
    Yes(Typist),
    /// Then it is not asked again until the next start.
    No,
}

struct Typist {
    portal: RemoteDesktop,
    session: Session<RemoteDesktop>,
}

impl fmt::Debug for Keyboard {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Keyboard").finish_non_exhaustive()
    }
}

impl Keyboard {
    /// A desktop without this portal is no error: `jirlee-lab toggle` can be bound to a key there.
    pub fn watch(key: TalkKey, heard: impl Fn(Key) + Send + 'static) -> Keyboard {
        let talk = Arc::<TalkKeyState>::default();
        let state = Arc::clone(&talk);
        let heard = move |key| {
            state.held.store(key == Key::TalkDown, Relaxed);
            state.is_told.fetch_or(key == Key::TalkUp, Relaxed);
            heard(key);
        };
        thread::spawn(move || {
            if let Err(e) = executor::block_on(listen(key, heard)) {
                eprintln!("jirlee-lab: {e}; bind `jirlee-lab toggle` to a key in the settings of the desktop");
            }
        });
        Keyboard { talk, typist: Mutex::default() }
    }

    /// The desktop does not tell which modifiers are held. The talk key is usually a combination, though,
    /// and they are let go together.
    pub fn wait_until_free(&self) {
        const STEP: Duration = Duration::from_millis(20);
        const FINGERS: Duration = Duration::from_millis(200);
        while self.talk.held.load(Relaxed) && self.talk.is_told.load(Relaxed) {
            thread::sleep(STEP);
        }
        thread::sleep(FINGERS);
    }

    pub fn paste(&self) -> Result<()> {
        let mut typist = self.typist.lock().unwrap_or_else(PoisonError::into_inner);
        executor::block_on(async {
            // a session that no longer works is not kept, and the next paste asks for a new one
            let ready = match std::mem::take(&mut *typist) {
                Hired::Yes(ready) => ready,
                Hired::NotAsked => match Typist::hire().await {
                    Err(ashpd::Error::Response(ResponseError::Cancelled)) => {
                        *typist = Hired::No;
                        return Err(declined());
                    }
                    hired => hired?,
                },
                Hired::No => {
                    *typist = Hired::No;
                    return Err(declined());
                }
            };
            ready.paste().await?;
            *typist = Hired::Yes(ready);
            Ok(())
        })
    }
}

fn declined() -> Error {
    Error::Portal("the user does not want it to type".to_owned())
}

async fn listen(key: TalkKey, heard: impl Fn(Key)) -> Result<()> {
    // fails when no desktop file is installed; some desktops do not mind
    let _ = ashpd::register_host_app(APP_ID.try_into()?).await;
    let portal = GlobalShortcuts::new().await?;
    let session = portal.create_session(Default::default()).await?;
    let (down, up) = (portal.receive_activated().await?, portal.receive_deactivated().await?);
    let talk = NewShortcut::new("talk", "Jirlee Lab").preferred_trigger(trigger(key));
    portal.bind_shortcuts(&session, &[talk], None, Default::default()).await?.response()?;
    let mut keys = stream::select(down.map(|_| Key::TalkDown), up.map(|_| Key::TalkUp));
    while let Some(key) = keys.next().await {
        heard(key);
    }
    Ok(())
}

impl Typist {
    /// Asks for permission. The desktop gives a token with which it will not ask again.
    async fn hire() -> ashpd::Result<Typist> {
        let token_file = paths::state_dir().join("paste-permission");
        let token = fs::read_to_string(&token_file).ok();
        let portal = RemoteDesktop::new().await?;
        let session = portal.create_session(Default::default()).await?;
        let devices = SelectDevicesOptions::default().set_devices(Some(DeviceType::Keyboard.into())).set_persist_mode(PersistMode::ExplicitlyRevoked);
        portal.select_devices(&session, devices.set_restore_token(token.as_deref())).await?.response()?;
        let granted = portal.start(&session, None, Default::default()).await?.response()?;
        if let Some(token) = granted.restore_token() {
            // without the file it asks again next time, which is no reason to fail
            let _ = jirlee_core::files::replace(&token_file, token.as_bytes());
        }
        // the window of the question has to go before the cursor is back in its place
        thread::sleep(Duration::from_millis(500));
        Ok(Typist { portal, session })
    }

    async fn paste(&self) -> Result<()> {
        for (key, state) in [(SHIFT, KeyState::Pressed), (INSERT, KeyState::Pressed), (INSERT, KeyState::Released), (SHIFT, KeyState::Released)] {
            self.portal.notify_keyboard_keysym(&self.session, key, state, Default::default()).await?;
        }
        Ok(())
    }
}
