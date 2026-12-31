//! Earlier dictations, so that no words are lost when a paste goes wrong. Text only, never sound.

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Error, Language, Result, files};

/// The oldest entries make room beyond this many, except those with a star.
const MOST: usize = 500;

/// One dictation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// When it was spoken, in seconds since 1970.
    pub time: u64,
    /// The language spoken.
    pub language: Language,
    /// What was written.
    pub text: String,
    /// The user wants to keep it.
    #[serde(default)]
    pub starred: bool,
}

/// The list of dictations, newest first, kept in a file.
#[derive(Debug)]
pub struct History {
    path: PathBuf,
    entries: Vec<Entry>,
}

impl History {
    /// Reads the file. A missing or damaged one gives an empty history, and an entry of a later version,
    /// say in a new language, is left out.
    pub fn open(path: impl Into<PathBuf>) -> History {
        let path = path.into();
        let entries = fs::read(&path).map(|data| serde_json::from_slice::<Vec<Value>>(&data).inspect_err(|_| files::set_aside(&path)));
        let entries = entries.ok().and_then(std::result::Result::ok).unwrap_or_default();
        History { path, entries: entries.into_iter().filter_map(|e| serde_json::from_value(e).ok()).collect() }
    }

    /// Every dictation, newest first.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Remembers a dictation that has just ended.
    pub fn add(&mut self, language: Language, text: String) -> Result<()> {
        let time = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_secs());
        self.entries.insert(0, Entry { time, language, text, starred: false });
        if self.entries.len() > MOST
            && let Some(oldest) = self.entries.iter().rposition(|e| !e.starred)
        {
            self.entries.remove(oldest);
        }
        self.save()
    }

    /// Gives one dictation a star or takes it away. An index that does not exist is ignored.
    pub fn star(&mut self, index: usize) -> Result<()> {
        if let Some(entry) = self.entries.get_mut(index) {
            entry.starred = !entry.starred;
        }
        self.save()
    }

    /// Forgets one dictation and hands it out, in case that was a mistake. An index that does not exist is
    /// ignored.
    pub fn remove(&mut self, index: usize) -> Result<Vec<Entry>> {
        let forgotten = if index < self.entries.len() { vec![self.entries.remove(index)] } else { Vec::new() };
        self.save().map(|()| forgotten)
    }

    /// Forgets everything and hands it out.
    pub fn clear(&mut self) -> Result<Vec<Entry>> {
        let forgotten = std::mem::take(&mut self.entries);
        self.save().map(|()| forgotten)
    }

    /// Gives a dictation another text. One that is not there any more is ignored.
    pub fn correct(&mut self, entry: &Entry, text: &str) -> Result<()> {
        if let Some(entry) = self.entries.iter_mut().find(|e| e.time == entry.time && e.text == entry.text) {
            text.clone_into(&mut entry.text);
        }
        self.save()
    }

    /// Takes back what was forgotten by mistake.
    pub fn restore(&mut self, mut forgotten: Vec<Entry>) -> Result<()> {
        forgotten.append(&mut self.entries);
        forgotten.sort_by_key(|e| std::cmp::Reverse(e.time));
        self.entries = forgotten;
        self.save()
    }

    fn save(&self) -> Result<()> {
        let data = serde_json::to_vec(&self.entries).map_err(|e| Error::io(&self.path)(e.into()))?;
        files::replace(&self.path, &data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_comes_first_and_the_oldest_make_room() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("history.json");
        let mut history = History::open(&path);
        history.entries = vec![Entry { time: 1, language: Language::Kurmanji, text: "kevn".into(), starred: false }; MOST];
        history.star(MOST - 1).unwrap();
        history.add(Language::Sorani, "نوێ".into()).unwrap();
        history.remove(1).unwrap();
        let read = History::open(&path);
        assert_eq!((read.entries().len(), read.entries()[0].text.as_str()), (MOST - 1, "نوێ"));
        assert!(read.entries().last().is_some_and(|e| e.starred), "it stays although it is the oldest");
        history.clear().unwrap();
        assert!(History::open(&path).entries().is_empty());
    }

    #[test]
    fn what_was_forgotten_comes_back_to_its_place() {
        let dir = tempfile::tempdir().unwrap();
        let mut history = History::open(dir.path().join("history.json"));
        let entry = |time| Entry { time, language: Language::Sorani, text: time.to_string(), starred: false };
        history.entries = [5, 3, 1].map(entry).to_vec();
        let forgotten = history.remove(1).unwrap();
        assert_eq!(forgotten, [entry(3)]);
        history.restore(forgotten).unwrap();
        assert_eq!(history.entries(), [5, 3, 1].map(entry));
        history.correct(&entry(3), "sê").unwrap();
        assert_eq!(history.entries()[1].text, "sê");
        history.correct(&Entry { text: "sê".into(), ..entry(3) }, "3").unwrap();
        let everything = history.clear().unwrap();
        history.entries.push(entry(9));
        history.restore(everything).unwrap();
        assert_eq!(history.entries(), [9, 5, 3, 1].map(entry), "what was said in the meantime stays");
        assert!(history.remove(7).unwrap().is_empty());
    }

    #[test]
    fn what_cannot_be_read_does_not_take_the_rest_with_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("history.json");
        fs::write(&path, r#"[{"time":2,"language":"tlh","text":"nuqneH"},{"time":1,"language":"kmr","text":"silav"}]"#).unwrap();
        assert_eq!(History::open(&path).entries(), [Entry { time: 1, language: Language::Kurmanji, text: "silav".into(), starred: false }]);
        fs::write(&path, "[{").unwrap();
        assert!(History::open(&path).entries().is_empty());
        assert_eq!(fs::read_to_string(dir.path().join("history.json.damaged")).unwrap(), "[{");
    }
}
