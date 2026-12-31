//! What Jirlee Lab needs from a Linux desktop: the talk key, the microphone, silence around it, pasting, file dialogs,
//! a place for its key, a warning before screenshots, starting with the session and running only once.
//!
//! The window itself always runs on X11, on Wayland desktops through `XWayland`: a panel that floats
//! above other windows without taking the cursor away from them is not possible for ordinary Wayland
//! windows. Keys and pasting on Wayland go through the desktop portals.

pub mod autostart;
mod clipboard;
mod ending;
mod error;
pub mod files;
mod hush;
pub mod instance;
mod keyboard;
pub mod microphone;
mod portal;
pub mod screenshots;
pub mod secrets;
mod x11;

pub use clipboard::Clipboard;
pub use ending::when_asked_to_end;
pub use error::{Error, Result};
pub use hush::Hush;
pub use keyboard::{Key, Keyboard};
pub use microphone::Microphone;
pub use x11::{Screen, has_compositor};

/// The name of the desktop file and of the app towards the desktop.
pub const APP_ID: &str = "io.github.jirlee.JirleeLab";

/// Whether the desktop is a Wayland one, where only the portals can watch keys and paste.
pub fn is_wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some_and(|name| !name.is_empty())
}
