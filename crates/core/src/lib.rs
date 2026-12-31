//! The part of Jirlee Lab that does not depend on a desktop: languages, model files, speech
//! recognition, dictation, subtitles, documents, preferences and history.
//!
//! Recognition runs on this computer with Telegram's tinyasr engine. Only [`models::Downloader`]
//! uses the network, and only when it is asked to fetch a model.

pub mod dictation;
pub mod document;
mod error;
pub mod files;
pub mod history;
pub mod language;
pub mod media;
pub mod models;
pub mod paths;
pub mod preferences;
pub mod recognition;
pub mod text;
pub mod vault;

pub use error::{Error, Result};
pub use language::Language;
pub use tinyasr::Word;

/// Samples per second of all audio inside the app: mono, 16 kHz.
pub const SAMPLE_RATE: usize = tinyasr::SAMPLE_RATE as usize;
