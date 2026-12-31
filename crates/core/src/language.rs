//! The languages the app writes, and what the engine calls them.
//!
//! The engine knows no plain "Kurdish", only `ku-Sorani` and `ku-Kurmanji`: one model, two settings,
//! two alphabets. Asked for `ku` it silently takes Kurmanji, so that code is never passed on.

use serde::{Deserialize, Serialize};

/// A language the app can write, and show its interface in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Language {
    /// Central Kurdish, written in Arabic letters. The default language of the app.
    #[default]
    #[serde(rename = "ckb")]
    Sorani,
    /// Northern Kurdish, written in Latin letters.
    #[serde(rename = "kmr")]
    Kurmanji,
    /// English.
    #[serde(rename = "en")]
    English,
}

impl Language {
    /// Every language, the default first.
    pub const ALL: [Language; 3] = [Language::Sorani, Language::Kurmanji, Language::English];

    /// The language with this standard code ("ckb") or engine code ("ku-Sorani"), in any case.
    ///
    /// Plain "ku" is no answer: it does not say which Kurdish.
    pub fn from_code(code: &str) -> Option<Language> {
        let is = |known: &str| known.eq_ignore_ascii_case(code.trim());
        Language::ALL.into_iter().find(|l| is(l.code()) || is(l.engine_code()))
    }

    /// The standard code (ISO 639).
    pub fn code(self) -> &'static str {
        match self {
            Language::Sorani => "ckb",
            Language::Kurmanji => "kmr",
            Language::English => "en",
        }
    }

    /// The code the engine and its language detector use.
    pub(crate) fn engine_code(self) -> &'static str {
        match self {
            Language::Sorani => "ku-Sorani",
            Language::Kurmanji => "ku-Kurmanji",
            Language::English => "en",
        }
    }

    /// The name in English.
    pub fn english_name(self) -> &'static str {
        match self {
            Language::Sorani => "Kurdish (Sorani)",
            Language::Kurmanji => "Kurdish (Kurmanji)",
            Language::English => "English",
        }
    }

    /// The name in the language itself.
    pub fn native_name(self) -> &'static str {
        match self {
            Language::Sorani => "کوردیی ناوەندی (سۆرانی)",
            Language::Kurmanji => "Kurdî (Kurmancî)",
            Language::English => "English",
        }
    }

    /// A number as the language writes it: Sorani has digits of its own.
    pub fn number(self, value: impl ToString) -> String {
        let digit = |c: char| match (self, c.to_digit(10)) {
            (Language::Sorani, Some(digit)) => char::from_u32('٠' as u32 + digit).unwrap_or(c),
            _ => c,
        };
        value.to_string().chars().map(digit).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_are_found_by_either_code_in_any_case() {
        for language in Language::ALL {
            assert_eq!(Language::from_code(language.code()), Some(language));
            assert_eq!(Language::from_code(&language.engine_code().to_uppercase()), Some(language));
        }
    }

    #[test]
    fn plain_kurdish_is_refused_because_it_is_ambiguous() {
        assert_eq!(Language::from_code("ku"), None);
    }

    #[test]
    fn sorani_has_digits_of_its_own() {
        assert_eq!(Language::Sorani.number("2:05"), "٢:٠٥");
        assert_eq!(Language::Kurmanji.number(43), "43");
    }
}
