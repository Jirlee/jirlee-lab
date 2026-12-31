//! Earlier dictations, so that no words are lost when a paste goes wrong. Text only, never sound, and encrypted.

use std::cmp::Reverse;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use std::{fs, mem};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::vault::{Key, Refusal};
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

/// The list of dictations, newest first, kept in an encrypted file.
#[derive(Debug)]
pub struct History {
    path: PathBuf,
    /// Without it nothing is read or written.
    key: Option<Key>,
    entries: Vec<Entry>,
}

impl History {
    /// A history that is still locked. Until [`History::unlock`] it only remembers what is said, and
    /// the file stays as it is.
    pub fn new(path: impl Into<PathBuf>) -> History {
        History { path: path.into(), key: None, entries: Vec::new() }
    }

    /// Whether something was kept before, for which the right key is needed.
    pub fn is_sealed(&self) -> bool {
        self.path.exists()
    }

    /// Whether there is a file, encrypted or from before version 0.3.
    pub fn has_file(&self) -> bool {
        self.is_sealed() || self.plain_file().exists()
    }

    /// Whether the key is still missing.
    pub fn is_locked(&self) -> bool {
        self.key.is_none()
    }

    /// Reads the file and adds what was said in the meantime. A damaged file is set aside, and an entry of a
    /// later version, say in a new language, is left out. With the wrong key everything stays as it was.
    pub fn unlock(&mut self, key: Key) -> Result<()> {
        if self.key.is_some() {
            return Ok(());
        }
        let mut kept = match read(&self.path)?.map(|sealed| key.open(&sealed)) {
            Some(Err(Refusal::OtherKey)) => return Err(Error::OtherKey),
            Some(Err(Refusal::Damaged)) => {
                files::set_aside(&self.path);
                Vec::new()
            }
            Some(Ok(plain)) => parse(&self.path, &plain),
            None => Vec::new(),
        };
        // up to version 0.2 it was not encrypted
        let old = self.plain_file();
        let old_text = read(&old)?;
        kept.extend(old_text.iter().flat_map(|text| parse(&old, text)));
        self.key = Some(key);
        if self.entries.is_empty() && old_text.is_none() {
            self.entries = kept;
            return Ok(());
        }
        self.restore(kept)?;
        files::remove(&old)
    }

    /// Deletes everything, also from the disk, and locks the history: its key is to be deleted as well.
    pub fn erase(&mut self) -> Result<()> {
        self.entries.clear();
        self.key = None;
        let sealed = files::erase(&self.path);
        files::erase(&self.plain_file()).and(sealed)
    }

    fn plain_file(&self) -> PathBuf {
        self.path.with_extension("json")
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
        let forgotten = mem::take(&mut self.entries);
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
        self.entries.append(&mut forgotten);
        self.entries.sort_by_key(|e| Reverse(e.time));
        self.save()
    }

    fn save(&self) -> Result<()> {
        let Some(key) = &self.key else { return Ok(()) };
        let data = serde_json::to_vec(&self.entries).map_err(|e| Error::io(&self.path)(e.into()))?;
        files::replace(&self.path, &key.seal(&data)?)
    }
}

/// What is in a file, if there is one.
fn read(path: &Path) -> Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        data => data.map(Some).map_err(Error::io(path)),
    }
}

fn parse(path: &Path, text: &[u8]) -> Vec<Entry> {
    let entries: Vec<Value> = serde_json::from_slice(text).inspect_err(|_| files::set_aside(path)).unwrap_or_default();
    entries.into_iter().filter_map(|e| serde_json::from_value(e).ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(time: u64) -> Entry {
        Entry { time, language: Language::Sorani, text: time.to_string(), starred: false }
    }

    fn open(path: &Path, key: &Key) -> History {
        let mut history = History::new(path);
        history.unlock(key.clone()).unwrap();
        history
    }

    #[test]
    fn the_newest_comes_first_and_the_oldest_make_room() {
        let dir = tempfile::tempdir().unwrap();
        let (path, key) = (dir.path().join("history.sealed"), Key::random().unwrap());
        let mut history = open(&path, &key);
        history.entries = vec![Entry { time: 1, language: Language::Kurmanji, text: "kevn".into(), starred: false }; MOST];
        history.star(MOST - 1).unwrap();
        history.add(Language::Sorani, "نوێ".into()).unwrap();
        history.remove(1).unwrap();
        let read = open(&path, &key);
        assert_eq!((read.entries().len(), read.entries()[0].text.as_str()), (MOST - 1, "نوێ"));
        assert!(read.entries().last().is_some_and(|e| e.starred), "it stays although it is the oldest");
        history.clear().unwrap();
        assert!(open(&path, &key).entries().is_empty());
    }

    #[test]
    fn what_was_forgotten_comes_back_to_its_place() {
        let mut history = History::new("nowhere");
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
    fn nobody_reads_the_file_without_its_key() {
        let dir = tempfile::tempdir().unwrap();
        let (path, key) = (dir.path().join("history.sealed"), Key::random().unwrap());
        open(&path, &key).add(Language::Kurmanji, "razek".into()).unwrap();
        let sealed = fs::read(&path).unwrap();
        assert!(!String::from_utf8_lossy(&sealed).contains("razek"));

        let mut locked = History::new(&path);
        assert!(locked.is_sealed());
        assert!(matches!(locked.unlock(Key::random().unwrap()), Err(Error::OtherKey)));
        locked.add(Language::Kurmanji, "paşê".into()).unwrap();
        assert_eq!(fs::read(&path).unwrap(), sealed, "a file that cannot be read is not touched");
        locked.unlock(key.clone()).unwrap();
        let texts: Vec<String> = open(&path, &key).entries().iter().map(|e| e.text.clone()).collect();
        assert_eq!(texts, ["paşê", "razek"], "and what was said meanwhile is not lost");
    }

    #[test]
    fn a_history_that_was_not_encrypted_becomes_so() {
        let dir = tempfile::tempdir().unwrap();
        let (path, old, key) = (dir.path().join("history.sealed"), dir.path().join("history.json"), Key::random().unwrap());
        fs::write(&old, r#"[{"time":2,"language":"tlh","text":"nuqneH"},{"time":1,"language":"kmr","text":"silav"}]"#).unwrap();
        let expected = [Entry { time: 1, language: Language::Kurmanji, text: "silav".into(), starred: false }];
        assert_eq!(open(&path, &key).entries(), expected, "what cannot be read does not take the rest with it");
        assert!(!old.exists());
        assert_eq!(open(&path, &key).entries(), expected);
    }

    #[test]
    fn damaged_files_are_set_aside_until_everything_is_erased() {
        let dir = tempfile::tempdir().unwrap();
        let (path, key) = (dir.path().join("history.sealed"), Key::random().unwrap());
        fs::write(&path, "nonsense").unwrap();
        fs::write(dir.path().join("history.json"), "[{").unwrap();
        let mut history = open(&path, &key);
        assert!(history.entries().is_empty());
        assert_eq!(fs::read_to_string(dir.path().join("history.sealed.damaged")).unwrap(), "nonsense");
        assert_eq!(fs::read_to_string(dir.path().join("history.json.damaged")).unwrap(), "[{");
        history.add(Language::Sorani, "نهێنی".into()).unwrap();
        history.erase().unwrap();
        assert!(history.entries().is_empty());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
        history.unlock(Key::random().unwrap()).unwrap();
        assert!(history.entries().is_empty(), "it goes on with a new key");
    }
}
