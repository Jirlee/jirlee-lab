//! Dictation: what the talk key means. The words come from
//! [`Recognizer::listen`](crate::recognition::Recognizer::listen).

mod talk;

pub use talk::{Action, Talk, TalkKey, TalkMode};
