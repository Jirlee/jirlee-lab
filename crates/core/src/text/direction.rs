//! From which side a text is read.

use unicode_bidi::{BidiClass, bidi_class};

/// Whether a line of text begins on the right. The first letter decides, as Unicode has it, except that a
/// foreign name at the beginning does not turn a Sorani sentence around.
pub fn reads_right_to_left(text: &str) -> bool {
    let words: Vec<bool> = text.split_whitespace().filter_map(starts_right_to_left).collect();
    let share = words.iter().filter(|word| **word).count();
    words.first() == Some(&true) || share * 3 > words.len()
}

/// None for a number and for punctuation.
fn starts_right_to_left(word: &str) -> Option<bool> {
    word.chars().find_map(|c| match bidi_class(c) {
        BidiClass::L => Some(false),
        BidiClass::R | BidiClass::AL => Some(true),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_foreign_name_does_not_turn_a_sentence_around() {
        for text in ["سڵاو لە هەمووان.", "GitHub بکەرەوە", "2026 ساڵی نوێ", "سڵاو John Smith Miller"] {
            assert!(reads_right_to_left(text), "{text}");
        }
        for text in ["Silav li hemûyan.", "We met in هەولێر yesterday evening", "", "12:30"] {
            assert!(!reads_right_to_left(text), "{text}");
        }
    }
}
