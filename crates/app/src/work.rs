//! What takes too long for the interface's thread. Each job runs on a thread of its own and reports
//! back; nothing in here knows what the interface looks like.

pub mod dictation;
pub mod downloads;
pub mod files;
pub mod pasting;
pub mod trial;
