//! Turns recorded speech into timed words.

mod engine;
mod live;
mod recognizer;

pub use live::LiveText;
pub use recognizer::{LanguageChoice, Recognizer, Settings, Transcript};
use tinyasr::Word;

/// The words as text, with spaces and line breaks where they belong.
pub fn join<'a>(words: impl IntoIterator<Item = &'a Word>) -> String {
    let mut text = String::new();
    for word in words {
        let is_apart = !word.join && !word.text.starts_with('\n');
        if is_apart && text.ends_with(|before| before != '\n') {
            text.push(' ');
        }
        text.push_str(&word.text);
    }
    text
}
