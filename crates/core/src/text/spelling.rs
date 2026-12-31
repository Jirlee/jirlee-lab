//! Kurdish as different keyboards write it.

/// A text as others are compared with it: no case, no punctuation, no spaces, one spelling for letters that
/// keyboards type in several ways.
pub(super) fn plain(text: &str) -> String {
    // Kurdish ە is often typed as ه and a zero-width non-joiner
    text.replace("ه\u{200c}", "ە")
        .chars()
        .filter(|c| c.is_alphanumeric())
        .map(|c| match c {
            'ي' | 'ى' => 'ی',
            'ك' => 'ک',
            'ھ' => 'ه',
            c => c,
        })
        .flat_map(char::to_lowercase)
        .collect()
}

/// Whether every word that somebody looks for is somewhere in the text, however it is spelled.
pub fn mentions(text: &str, wanted: &str) -> bool {
    let text = plain(text);
    wanted.split_whitespace().all(|word| text.contains(&plain(word)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kurdish_letters_typed_differently_are_the_same_word() {
        // كه‌ركوك, typed on an Arabic keyboard, and کەرکووک's letters as the model writes them
        assert_eq!(plain("كه\u{200c}ركوك"), plain("کەرکوک"));
        assert_eq!(plain("ھەولێر"), plain("هەولێر"));
        assert_ne!(plain("هەولێر"), plain("ەەولێر"), "ه and ە stay two letters");
    }

    #[test]
    fn words_are_found_in_any_order_and_spelling() {
        let text = "ئەمڕۆ لە هەولێر کتێبێکم کڕی.";
        assert!(mentions(text, "كتێب ھەولێر"));
        assert!(!mentions(text, "کتێب سلێمانی"));
        assert!(mentions("Silav, Kurdistan!", "kurdistan sil"));
        assert!(mentions(text, "  "), "whoever looks for nothing sees everything");
    }
}
