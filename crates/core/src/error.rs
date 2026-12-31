//! Everything that can go wrong, as values an interface can explain in the user's language.

use std::io;
use std::path::{Path, PathBuf};

use crate::Language;

/// The result of anything in this crate that can fail.
pub type Result<T> = std::result::Result<T, Error>;

/// Why something did not work. The texts are English and meant for the command line and logs.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The files this language needs are not all installed.
    #[error("no model is installed for {}", .0.english_name())]
    ModelMissing(Language),
    /// There is no language to choose from.
    #[error("no language model is installed")]
    NoModels,
    /// The speech detector is missing, without which nothing can be done.
    #[error("{0} is missing; download any language to get it")]
    DetectorMissing(&'static str),
    /// A model file is there but cannot be used.
    #[error("the model file {0} is damaged; remove it and download it again")]
    ModelDamaged(String),
    /// The recognizer refused the request.
    #[error("the recognizer failed: {0}")]
    Recognizer(String),
    /// The file is not one of the published model files.
    #[error("{} is not a known model file, or it is incomplete", .0.display())]
    UnknownModelFile(PathBuf),
    /// The download did not get through.
    #[error("the download of {file} failed: {reason}")]
    Download {
        /// The model file that was being fetched.
        file: String,
        /// What the network or the server answered.
        reason: String,
    },
    /// The downloaded bytes are not the published ones.
    #[error("the download of {0} does not match its checksum; try again")]
    ChecksumMismatch(String),
    /// The audio format needs ffmpeg, which is not installed.
    #[error("{} needs ffmpeg to be read; install ffmpeg and try again", .0.display())]
    FfmpegMissing(PathBuf),
    /// The file holds no sound that can be read.
    #[error("no audio could be read from {}", .0.display())]
    UnreadableAudio(PathBuf),
    /// The recording was read but nobody speaks in it.
    #[error("no speech was found in {}", .0.display())]
    NoSpeech(PathBuf),
    /// The history was sealed with a key that is not here.
    #[error("the history was encrypted with another key")]
    OtherKey,
    /// The system gave no random numbers, or the cipher refused.
    #[error("the encryption does not work on this computer")]
    Encryption,
    /// The caller asked to stop.
    #[error("stopped")]
    Cancelled,
    /// A file or folder could not be read or written.
    #[error("{}: {source}", .path.display())]
    Io {
        /// The file or folder.
        path: PathBuf,
        /// What the system answered.
        source: io::Error,
    },
}

impl Error {
    /// For `map_err`: an input/output error together with the path it is about.
    pub(crate) fn io(path: impl AsRef<Path>) -> impl FnOnce(io::Error) -> Error {
        let path = path.as_ref().to_path_buf();
        move |source| Error::Io { path, source }
    }
}
