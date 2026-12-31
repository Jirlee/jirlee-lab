//! "My words": the user's own names, and what to write when something else was heard.

use tinyasr::Word;

use super::corrections::Correction;
use super::spelling::plain;

/// Names and rewriting rules, read from a plain text file.
///
/// ```text
/// # one name per line: recognition leans toward it
/// Jirlee
/// # heard = written
/// گیت هەب = GitHub
/// ```
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WordList {
    phrases: Vec<String>,
    rules: Vec<Rule>,
}

#[derive(Clone, Debug, PartialEq)]
struct Rule {
    /// The words to look for, as [`plain`] spells them.
    heard: Vec<String>,
    written: String,
}

/// What a line of the file says.
enum Entry {
    Name(String),
    Rule(Rule),
}

impl Entry {
    /// None for a comment, an empty line and half a rule.
    fn read(line: &str) -> Option<Entry> {
        let said = line.trim();
        match said.split_once('=') {
            _ if said.starts_with('#') => None,
            Some((heard, written)) => Rule::new(heard, written).map(Entry::Rule),
            None => (!said.is_empty()).then(|| Entry::Name(said.into())),
        }
    }
}

impl WordList {
    /// Reads the file format shown above. Empty lines, comments and incomplete rules are skipped.
    pub fn parse(text: &str) -> WordList {
        let mut list = WordList::default();
        // some editors begin a file with an invisible mark
        for entry in text.trim_start_matches('\u{feff}').lines().filter_map(Entry::read) {
            match entry {
                Entry::Name(name) => list.phrases.push(name),
                Entry::Rule(rule) => list.rules.push(rule),
            }
        }
        list
    }

    /// Writes a rule for a correction into the text of a list, in place of an older one for the same words.
    pub fn with(list: &str, correction: &Correction) -> String {
        let Correction { heard, written } = correction;
        let new = Rule::new(heard, written);
        let is_old = |line: &&str| matches!((Entry::read(line), &new), (Some(Entry::Rule(old)), Some(new)) if old.heard == new.heard);
        let kept: String = list.trim_end().lines().filter(|line| !is_old(line)).map(|line| format!("{line}\n")).collect();
        format!("{kept}{heard} = {written}\n")
    }

    /// The names recognition should lean toward.
    pub(crate) fn phrases(&self) -> Vec<&str> {
        self.phrases.iter().map(String::as_str).collect()
    }

    /// Follows the rules, and leaves the punctuation around what they change.
    pub(crate) fn apply(&self, words: Vec<Word>) -> Vec<Word> {
        if self.rules.is_empty() {
            return words;
        }
        let keys: Vec<String> = words.iter().map(|w| plain(&w.text)).collect();
        let mut out = Vec::with_capacity(words.len());
        let mut i = 0;
        while i < words.len() {
            // "new york" comes before "new"
            let fits = |r: &&Rule| keys[i..].starts_with(&r.heard);
            let Some(rule) = self.rules.iter().filter(fits).max_by_key(|r| r.heard.len()) else {
                out.push(words[i].clone());
                i += 1;
                continue;
            };
            let (first, last) = (&words[i], &words[i + rule.heard.len() - 1]);
            let is_mark = |c: char| !c.is_alphanumeric();
            let lead = &first.text[..first.text.len() - first.text.trim_start_matches(is_mark).len()];
            let trail = &last.text[last.text.trim_end_matches(is_mark).len()..];
            out.push(Word { text: format!("{lead}{}{trail}", rule.written), start: first.start, end: last.end, join: first.join });
            i += rule.heard.len();
        }
        out
    }
}

impl Rule {
    fn new(heard: &str, written: &str) -> Option<Rule> {
        let heard: Vec<String> = heard.split_whitespace().map(plain).filter(|w| !w.is_empty()).collect();
        let written = written.trim().to_string();
        (!heard.is_empty() && !written.is_empty()).then_some(Rule { heard, written })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recognition::join;

    fn rewritten(rules: &str, text: &str) -> String {
        let words = text.split(' ').map(|t| Word { text: t.into(), start: 0.0, end: 0.0, join: false }).collect();
        join(&WordList::parse(rules).apply(words))
    }

    #[test]
    fn rules_keep_punctuation_and_match_spelling_variants() {
        let rules = "پریزنتەیشن = presentation\nگیت هەب = GitHub\nلاپتۆپ = laptop";
        assert_eq!(rewritten(rules, "ئەم پريزنتەيشن، باشە"), "ئەم presentation، باشە");
        assert_eq!(rewritten(rules, "لە گیت هەب."), "لە GitHub.");
        assert_eq!(rewritten(rules, "لاپ\u{200c}تۆپ نوێ"), "laptop نوێ");
        assert_eq!(rewritten(rules, "سڵاو جیهان"), "سڵاو جیهان");
        assert_eq!(rewritten("هه\u{200c}ولێر = Hewlêr", "لە ھەولێر."), "لە Hewlêr.");
    }

    #[test]
    fn a_correction_becomes_a_rule_and_replaces_the_last_one() {
        let correction = Correction { heard: "گیت ھەب".into(), written: "GitHub".into() };
        let list = WordList::with("Jirlee\n# گیت هەب = note\nگیت هەب = Github\na = b", &correction);
        assert_eq!(list, "Jirlee\n# گیت هەب = note\na = b\nگیت ھەب = GitHub\n");
        assert_eq!(rewritten(&list, "لە گیت هەب."), "لە GitHub.");
        assert_eq!(WordList::with("", &correction), "گیت ھەب = GitHub\n");
    }

    #[test]
    fn the_longest_rule_wins() {
        assert_eq!(rewritten("new = N\nnew york = NYC", "New York, new"), "NYC, N");
    }

    #[test]
    fn comments_and_half_rules_are_skipped() {
        let list = WordList::parse("\u{feff}# note\n\nJirlee\n= x\ny =\n");
        assert_eq!(list, WordList { phrases: vec!["Jirlee".into()], rules: vec![] });
    }
}
