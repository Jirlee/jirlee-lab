//! Model files: which exist, which are installed, and how to get them.

mod catalogue;
mod download;
mod store;

pub use catalogue::ModelFile;
pub(crate) use catalogue::{LANGUAGE_DETECTOR, SPEECH_DETECTOR};
pub use download::{Downloader, Progress};
pub use store::ModelStore;
