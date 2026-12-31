//! The folder that holds the installed model files.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use flate2::read::GzDecoder;
use sha1::{Digest, Sha1};

use super::catalogue::{ModelFile, SPEECH_DETECTOR};
use crate::{Error, Language, Result, files};

/// What packed files and unpacked models begin with.
const GZIP: [u8; 2] = [0x1f, 0x8b];
const MODEL: &[u8] = b"TZF";

/// The installed model files of one folder.
#[derive(Clone, Debug)]
pub struct ModelStore {
    dir: PathBuf,
}

impl ModelStore {
    /// A store in this folder. The folder is created when the first file arrives.
    pub fn new(dir: impl Into<PathBuf>) -> ModelStore {
        ModelStore { dir: dir.into() }
    }

    /// The folder.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Where a file is, or would be.
    pub fn path(&self, file: ModelFile) -> PathBuf {
        self.dir.join(file.name)
    }

    /// Whether a file is there. An empty one does not count.
    pub fn has(&self, file: ModelFile) -> bool {
        fs::metadata(self.path(file)).is_ok_and(|m| m.len() > 0)
    }

    /// Whether this language can be recognized now.
    pub fn is_ready(&self, language: Language) -> bool {
        ModelFile::needed_for(language).into_iter().all(|f| self.has(f))
    }

    /// The languages that can be recognized now.
    pub fn languages(&self) -> Vec<Language> {
        Language::ALL.into_iter().filter(|l| self.is_ready(*l)).collect()
    }

    /// Deletes a model file.
    pub fn remove(&self, file: ModelFile) -> Result<()> {
        let path = self.path(file);
        fs::remove_file(&path).map_err(Error::io(path))
    }

    /// Installs a model from a file, for computers without internet. It may be packed, as it is published, or not.
    pub fn import(&self, path: &Path) -> Result<ModelFile> {
        let data = fs::read(path).map_err(Error::io(path))?;
        let is_packed = data.starts_with(&GZIP);
        let checksum = is_packed.then(|| git_blob_id(&data));
        let is_this = |file: &ModelFile| match &checksum {
            Some(checksum) => file.git_blob == checksum,
            None => data.starts_with(MODEL) && path.file_name().is_some_and(|name| name == file.name),
        };
        let file = ModelFile::ALL.into_iter().find(is_this).ok_or_else(|| Error::UnknownModelFile(path.to_path_buf()))?;
        if is_packed {
            self.install(file, &data)?;
        } else {
            self.try_out(file, &data)?;
            files::replace(&self.path(file), &data)?;
        }
        Ok(file)
    }

    /// Loads an unpacked model, for which no checksum is known, before it may replace one that works.
    fn try_out(&self, file: ModelFile, model: &[u8]) -> Result<()> {
        let detector = fs::read(self.path(SPEECH_DETECTOR)).map_err(|_| Error::DetectorMissing(SPEECH_DETECTOR.name))?;
        let loaded = tinyasr::Models::load(tinyasr::Files { asr: model, vad: &detector });
        loaded.map(drop).map_err(|_| Error::ModelDamaged(file.name.into()))
    }

    /// Unpacks a compressed download, already checked, and puts it in place.
    pub(super) fn install(&self, file: ModelFile, compressed: &[u8]) -> Result<()> {
        let mut data = Vec::new();
        GzDecoder::new(compressed).read_to_end(&mut data).map_err(|_| Error::ModelDamaged(file.name.into()))?;
        files::replace(&self.path(file), &data)
    }
}

/// The id git gives a file with this content. The published models are pinned by it.
pub(super) fn git_blob_id(data: &[u8]) -> String {
    let mut hash = Sha1::new();
    hash.update(format!("blob {}\0", data.len()));
    hash.update(data);
    hash.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blob_ids_match_git() {
        // git hash-object of a file that holds "hello\n"
        assert_eq!(git_blob_id(b"hello\n"), "ce013625030ba8dba906f756967f9e9ca394464a");
    }

    #[test]
    fn a_language_is_ready_when_all_its_files_are_there() {
        let dir = tempfile::tempdir().unwrap();
        let store = ModelStore::new(dir.path());
        let write = |file: ModelFile, content: &str| fs::write(store.path(file), content).unwrap();
        for file in ModelFile::needed_for(Language::Sorani) {
            assert!(store.languages().is_empty());
            write(file, "model");
        }
        write(ModelFile::of(Language::English), "");
        assert_eq!(store.languages(), [Language::Sorani, Language::Kurmanji], "English is not there while its file is empty");
    }

    #[test]
    fn unknown_files_are_not_imported() {
        let dir = tempfile::tempdir().unwrap();
        let store = ModelStore::new(dir.path().join("models"));
        for (name, content) in [("ku.tzf", &b"not a model"[..]), ("ku.tzf.gz", &[0x1f, 0x8b, 8, 0]), ("other.tzf", b"TZF7")] {
            let path = dir.path().join(name);
            fs::write(&path, content).unwrap();
            assert!(matches!(store.import(&path), Err(Error::UnknownModelFile(_))), "{name}");
        }
        assert!(!store.dir().exists());
    }
}
