//! What can be learned from a text that the user has corrected.

use super::spelling::plain;

/// More words than this in a row were rewritten, not corrected.
const MOST: usize = 4;
/// Texts that differ in more places than this (words times words) are not compared.
const TOO_DIFFERENT: usize = 1_000_000;
/// What a sentence puts around a word. Other signs may belong to it, as in C++.
const MARKS: &[char] = &['.', ',', ';', ':', '!', '?', '…', '،', '؛', '؟', '"', '«', '»', '“', '”', '(', ')'];

/// Words that were written differently from what the user wanted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Correction {
    /// What was written.
    pub heard: String,
    /// What it should have been.
    pub written: String,
}

/// Finds the words that differ between a text and its corrected version. Words that were only added, taken
/// away or given other punctuation teach nothing.
pub fn corrections(before: &str, after: &str) -> Vec<Correction> {
    let (old, new) = (split(before), split(after));
    // what is the same at both ends does not have to be compared with everything
    let start = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
    let end = old[start..].iter().rev().zip(new[start..].iter().rev()).take_while(|(a, b)| a == b).count();
    let (old, new) = (&old[start..old.len() - end], &new[start..new.len() - end]);
    if old.len() * new.len() > TOO_DIFFERENT {
        return Vec::new();
    }

    // how many words the rest of both texts have in common, from every pair of places on
    let mut common = vec![vec![0_u32; new.len() + 1]; old.len() + 1];
    for (i, a) in old.iter().enumerate().rev() {
        for (j, b) in new.iter().enumerate().rev() {
            common[i][j] = if a == b { common[i + 1][j + 1] + 1 } else { common[i + 1][j].max(common[i][j + 1]) };
        }
    }

    let mut found: Vec<Correction> = Vec::new();
    let mut learn = |heard: &[&str], written: &[&str]| found.extend(correction(heard, written));
    let (mut i, mut j, mut from, mut to) = (0, 0, 0, 0);
    while i < old.len() && j < new.len() {
        if old[i] == new[j] {
            learn(&old[from..i], &new[to..j]);
            (i, j) = (i + 1, j + 1);
            (from, to) = (i, j);
        } else if common[i + 1][j] >= common[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    learn(&old[from..], &new[to..]);
    // the same mistake twice is one lesson
    let mut seen = Vec::new();
    found.retain(|c| {
        !seen.contains(c) && {
            seen.push(c.clone());
            true
        }
    });
    found
}

fn split(text: &str) -> Vec<&str> {
    text.split_whitespace().map(|word| word.trim_matches(MARKS)).filter(|word| !word.is_empty()).collect()
}

fn correction(heard: &[&str], written: &[&str]) -> Option<Correction> {
    let few = 1..=MOST;
    let correction = Correction { heard: heard.join(" "), written: written.join(" ") };
    // a sign or an equals sign could not be found again as a rule
    let is_rule = !plain(&correction.heard).is_empty() && !correction.heard.starts_with('#') && !correction.heard.contains('=');
    (few.contains(&heard.len()) && few.contains(&written.len()) && is_rule).then_some(correction)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn learned(before: &str, after: &str) -> Vec<(String, String)> {
        corrections(before, after).into_iter().map(|c| (c.heard, c.written)).collect()
    }

    fn pairs(expected: &[(&str, &str)]) -> Vec<(String, String)> {
        expected.iter().map(|(a, b)| ((*a).into(), (*b).into())).collect()
    }

    #[test]
    fn corrected_words_are_found() {
        assert_eq!(learned("من لە گیت هەب کار دەکەم.", "من لە GitHub کار دەکەم."), pairs(&[("گیت هەب", "GitHub")]));
        assert_eq!(learned("Ez li hewler im, li duhok", "Ez li Hewlêr im, li Duhok."), pairs(&[("hewler", "Hewlêr"), ("duhok", "Duhok")]));
        assert_eq!(learned("si plus baş e, si plus", "C++ baş e, C++"), pairs(&[("si plus", "C++")]), "once is enough");
    }

    #[test]
    fn what_is_not_a_misheard_word_teaches_nothing() {
        for (before, after) in [
            ("silav hevalno", "silav hevalno"),
            ("silav hevalno", "Tu çawa yî? silav hevalno!"),
            ("silav gelî hevalno", "silav hevalno."),
            ("yek du sê çar pênc şeş", "a b c d e f"),
            ("silav", ""),
            ("", "silav"),
            ("a=b", "c"),
        ] {
            assert_eq!(learned(before, after), [], "{before:?} -> {after:?}");
        }
    }
}
