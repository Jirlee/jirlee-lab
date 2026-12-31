//! A text on pages, to print it or to send it to somebody: a PDF file with its own font, in which Sorani
//! runs from right to left and every word can be searched for and copied.

mod letters;
mod pages;
mod typesetting;

use crate::Language;

/// Puts texts on A4 pages, one below the other. `title` is the name that programs show for the file, and
/// `language` the one its page numbers are in and that a screen reader speaks.
pub fn pdf(title: &str, language: Language, texts: &[&str]) -> Vec<u8> {
    pages::write(title, language, texts)
}
