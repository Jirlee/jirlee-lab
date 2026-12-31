//! The interface that `build.rs` made out of `ui/main.slint`, and how it writes values.

use jirlee_core::Language;

pub use generated::*;

#[allow(missing_docs, clippy::all, clippy::pedantic, clippy::unwrap_used, reason = "not written by hand")]
mod generated {
    slint::include_modules!();
}

/// The place of a language in the lists of the interface.
pub fn index(language: Language) -> i32 {
    Language::ALL.iter().position(|l| *l == language).map_or(0, |i| i as i32)
}

/// The language at a place in the lists of the interface.
pub fn language(index: i32) -> Language {
    at(&Language::ALL, index)
}

/// What stands at a place in a list. The interface never asks for more than there is.
pub fn at<T: Copy + Default>(list: &[T], index: i32) -> T {
    usize::try_from(index).ok().and_then(|i| list.get(i)).copied().unwrap_or_default()
}

/// A share from 0 to 1 in per cent.
pub fn percent(share: f32, language: Language) -> String {
    language.number(format!("{:.0}%", (share * 100.0).clamp(0.0, 100.0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_written_like_the_language() {
        assert_eq!(percent(0.426, Language::Sorani), "٤٣%");
        assert_eq!(percent(0.426, Language::Kurmanji), "43%");
    }

    #[test]
    fn every_language_has_its_place() {
        for l in Language::ALL {
            assert_eq!(language(index(l)), l);
        }
        assert_eq!(language(-1), Language::Sorani);
    }
}
