//! Everything the desktop can refuse.

use std::io;

/// The result of anything in this crate that can fail.
pub type Result<T> = std::result::Result<T, Error>;

/// Why the desktop did not do something. The texts are English and meant for logs.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Neither `PipeWire` nor `PulseAudio` answers.
    #[error("no sound server is running")]
    NoSoundServer,
    /// There is a sound server, but nothing to record with.
    #[error("no microphone is connected")]
    NoMicrophone,
    /// The microphone is there but cannot be used.
    #[error("the microphone cannot be used: {0}")]
    Microphone(String),
    /// The loudspeaker could not be muted.
    #[error("the loudspeaker cannot be muted: {0}")]
    Loudspeaker(String),
    /// The X server did not answer as expected.
    #[error("the display does not work: {0}")]
    Display(String),
    /// A desktop portal is missing or refused.
    #[error("the desktop portal refused: {0}")]
    Portal(String),
    /// The password store is there but closed, and the user did not open it.
    #[error("the password store of the desktop is locked")]
    PasswordStoreLocked,
    /// The password store does not work, or there is none although the key must be in one.
    #[error("the password store of the desktop does not answer: {0}")]
    PasswordStore(String),
    /// Something of this app could not be read or written.
    #[error(transparent)]
    Core(#[from] jirlee_core::Error),
    /// The clipboard could not be filled.
    #[error("the clipboard cannot be used: {0}")]
    Clipboard(String),
    /// Pasting had to wait for a key that was never let go.
    #[error("a key was held for too long to paste")]
    KeyHeld,
    /// A file or socket could not be read or written.
    #[error(transparent)]
    Io(#[from] io::Error),
}

impl From<ashpd::Error> for Error {
    fn from(error: ashpd::Error) -> Error {
        Error::Portal(error.to_string())
    }
}

impl From<zbus::Error> for Error {
    fn from(error: zbus::Error) -> Error {
        Error::PasswordStore(error.to_string())
    }
}

impl From<arboard::Error> for Error {
    fn from(error: arboard::Error) -> Error {
        Error::Clipboard(error.to_string())
    }
}

macro_rules! display_errors {
    ($($error:ty),*) => {
        $(impl From<$error> for Error {
            fn from(error: $error) -> Error {
                Error::Display(error.to_string())
            }
        })*
    };
}

display_errors!(x11rb::errors::ConnectError, x11rb::errors::ConnectionError, x11rb::errors::ReplyError);
