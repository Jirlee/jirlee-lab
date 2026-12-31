//! Every text of the interface has to exist in every language.

#![allow(clippy::unwrap_used, reason = "a test may fail this way")]

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

const HERE: &str = env!("CARGO_MANIFEST_DIR");

/// The text in quotation marks that begins here, and what comes after it.
fn quoted(text: &str) -> Option<(String, &str)> {
    let text = text.trim_start().strip_prefix('"')?;
    let mut end = 0;
    let mut escaped = false;
    for (i, c) in text.char_indices() {
        if c == '"' && !escaped {
            end = i;
            break;
        }
        escaped = c == '\\' && !escaped;
    }
    Some((text[..end].to_owned(), &text[end + 1..]))
}

/// Every text that the files of the interface ask to be translated, with its plural.
fn texts(folder: &Path, found: &mut BTreeSet<String>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            texts(&path, found);
            continue;
        }
        let source = fs::read_to_string(&path).unwrap();
        for call in source.split("@tr(").skip(1) {
            let (text, rest) = quoted(call).unwrap_or_else(|| panic!("a text in {}", path.display()));
            found.insert(text);
            found.extend(rest.trim_start().strip_prefix('|').and_then(quoted).map(|(plural, _)| plural));
        }
    }
}

/// The texts of a language that have a translation.
fn translated(language: &str) -> BTreeSet<String> {
    let file = fs::read_to_string(format!("{HERE}/lang/{language}/LC_MESSAGES/jirlee-lab.po")).unwrap();
    let mut done = BTreeSet::new();
    for entry in file.split("\n\n") {
        let is_missing = entry.lines().any(|l| l.starts_with("msgstr") && l.ends_with(" \"\""));
        for key in ["msgid ", "msgid_plural "] {
            let text = entry.lines().find_map(|l| l.strip_prefix(key)).and_then(quoted);
            done.extend(text.filter(|_| !is_missing).map(|(text, _)| text));
        }
    }
    done
}

#[test]
fn every_text_is_translated() {
    let mut wanted = BTreeSet::new();
    texts(&Path::new(HERE).join("ui"), &mut wanted);
    assert!(wanted.len() > 50, "the texts are found");
    for language in ["ckb", "kmr"] {
        let done = translated(language);
        let missing: Vec<_> = wanted.difference(&done).collect();
        assert!(missing.is_empty(), "{language} lacks {missing:#?}");
        let unused: Vec<_> = done.difference(&wanted).collect();
        assert!(unused.is_empty(), "{language} still has {unused:#?}");
    }
}
