//! The talk key and the keystroke that pastes, on whichever desktop this is.

use jirlee_core::dictation::TalkKey;

use crate::{Result, is_wayland, portal, x11};

/// What happened on the keyboard, whichever window the cursor is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// The talk key went down.
    TalkDown,
    /// The talk key went up.
    TalkUp,
    /// Escape went down.
    Escape,
    /// The key that takes a screenshot went down. On Wayland the desktop does not tell.
    Print,
    /// Any other key went down. Which one is not looked at.
    Other,
}

/// Watches the talk key and types the paste shortcut.
#[derive(Debug)]
pub struct Keyboard {
    system: System,
}

#[derive(Debug)]
enum System {
    X11(x11::Keyboard),
    Wayland(portal::Keyboard),
}

impl Keyboard {
    /// Starts to watch. `heard` is called on another thread.
    pub fn watch(key: TalkKey, heard: impl Fn(Key) + Send + 'static) -> Result<Keyboard> {
        let system = if is_wayland() { System::Wayland(portal::Keyboard::watch(key, heard)) } else { System::X11(x11::Keyboard::watch(key, heard)?) };
        Ok(Keyboard { system })
    }

    /// Changes the talk key. On Wayland the desktop's own settings decide about it instead.
    pub fn set_talk_key(&self, key: TalkKey) -> Result<()> {
        match &self.system {
            System::X11(keyboard) => keyboard.set_talk_key(key),
            System::Wayland(_) => Ok(()),
        }
    }

    /// While a dictation runs, Escape belongs to it and does nothing in other windows.
    pub fn take_escape(&self, take: bool) -> Result<()> {
        match &self.system {
            System::X11(keyboard) => keyboard.take_escape(take),
            System::Wayland(_) => Ok(()),
        }
    }

    /// Hides these windows of ours, named by their numbers on X11, the moment the Print key goes down. Only
    /// [`Keyboard::open_curtains`] shows them again.
    pub fn hang_curtains(&self, windows: &[u32]) -> Result<()> {
        match &self.system {
            System::X11(keyboard) => keyboard.hang_curtains(windows),
            System::Wayland(_) => Ok(()),
        }
    }

    /// Shows the windows again, once there is nothing on them that must not be seen.
    pub fn open_curtains(&self) -> Result<()> {
        match &self.system {
            System::X11(keyboard) => keyboard.open_curtains(),
            System::Wayland(_) => Ok(()),
        }
    }

    /// Waits until the user has let go of the keys that would change the meaning of a paste. Not for the
    /// interface's thread.
    pub fn wait_until_free(&self) -> Result<()> {
        match &self.system {
            System::X11(keyboard) => keyboard.wait_until_free(),
            System::Wayland(keyboard) => {
                keyboard.wait_until_free();
                Ok(())
            }
        }
    }

    /// Types Shift + Insert, which pastes in ordinary windows and in terminals alike. On Wayland the desktop
    /// may ask the user first, so this is not for the interface's thread either.
    pub fn paste(&self) -> Result<()> {
        match &self.system {
            System::X11(keyboard) => keyboard.paste(),
            System::Wayland(keyboard) => keyboard.paste(),
        }
    }
}
