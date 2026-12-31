//! The published model files: their names, sizes and checksums, as they are in the repository of tinyasr.

use crate::Language;

/// A model file as it is published: gzip-compressed, known by its git object id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModelFile {
    /// Its name once unpacked, such as `ku.tzf`.
    pub name: &'static str,
    /// Bytes of the compressed download.
    pub download_size: u64,
    /// The git blob id (SHA-1) of the compressed download.
    pub git_blob: &'static str,
}

/// Writes Sorani and Kurmanji.
const KURDISH: ModelFile = ModelFile { name: "ku.tzf", download_size: 36_787_172, git_blob: "de6b8d4792a4e1aaaba0ccf8cc228ff0fa72f65a" };
/// Writes English, the most accurate of the published models that do.
const ENGLISH: ModelFile = ModelFile { name: "en-ru-uk.tzf", download_size: 33_400_935, git_blob: "b3c9fc7d8f0270eaeae847dfb85d43e81450308f" };
/// Tells speech from silence.
pub(crate) const SPEECH_DETECTOR: ModelFile =
    ModelFile { name: "silero_vad.onnx", download_size: 1_936_861, git_blob: "a7c248644718ed29544de783889463a292995045" };
/// Tells which language is spoken.
pub(crate) const LANGUAGE_DETECTOR: ModelFile =
    ModelFile { name: "tinylid.bin", download_size: 3_878_012, git_blob: "80dfd7679551ab9c2e8e4319e77810aeadea3dd8" };

impl ModelFile {
    /// Every file the app can use. The detectors come first: the other files cannot be tried out
    /// without them.
    pub const ALL: [ModelFile; 4] = [SPEECH_DETECTOR, LANGUAGE_DETECTOR, KURDISH, ENGLISH];

    /// The model that writes this language. Sorani and Kurmanji share one.
    pub fn of(language: Language) -> ModelFile {
        match language {
            Language::Sorani | Language::Kurmanji => KURDISH,
            Language::English => ENGLISH,
        }
    }

    /// Every file this language needs: its model and the detectors.
    pub fn needed_for(language: Language) -> [ModelFile; 3] {
        [SPEECH_DETECTOR, LANGUAGE_DETECTOR, ModelFile::of(language)]
    }

    /// The languages this file writes; none for a detector.
    pub fn languages(self) -> impl Iterator<Item = Language> {
        Language::ALL.into_iter().filter(move |l| ModelFile::of(*l) == self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_kurdish_varieties_come_with_one_download() {
        assert_eq!(KURDISH.languages().collect::<Vec<_>>(), [Language::Sorani, Language::Kurmanji]);
        assert_eq!(ModelFile::needed_for(Language::Sorani), ModelFile::needed_for(Language::Kurmanji));
        assert_eq!(SPEECH_DETECTOR.languages().count(), 0);
    }
}
