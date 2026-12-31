//! Writes down whole recordings.
//!
//! The engine can take a long recording at once, but then it now and then leaves out a whole
//! sentence. So a recording is cut at its pauses. The pieces are read side by side, one on each
//! processor core. The cuts are in the middle of a pause, which costs fewer words than cutting where the
//! voice stops.

use std::ops::{ControlFlow, Range};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::mpsc;
use std::thread;

use tinyasr::Word;

use super::engine::Engine;
use crate::models::ModelStore;
use crate::text::WordList;
use crate::{Error, Language, Result, SAMPLE_RATE};

/// A pause this long ends a piece. Measured with `examples/evaluate.rs` on Kurdish, like the next one.
const PAUSE: usize = SAMPLE_RATE * 3 / 10;
/// A piece this long ends at the next breath, however short.
const LONGEST: usize = SAMPLE_RATE * 15;
/// A few words shorter than this stay with what follows, unless [`LONG_PAUSE`] comes between.
const SHORT: usize = SAMPLE_RATE * 3;
const LONG_PAUSE: usize = SAMPLE_RATE * 3 / 2;
/// How sure the detector must be that a few words are in another language than the recording. It is
/// seldom surer than this between Sorani and Kurmanji, even when it is right.
const SURE: f32 = 0.4;
/// Speech shorter than this says nothing about its language.
const TELLING: usize = SAMPLE_RATE * 5 / 4;
/// Silence after which the text goes on in a new line, in seconds.
const NEW_LINE: f32 = 1.5;

/// Which language to write.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LanguageChoice {
    /// Always this one. The surest way.
    Fixed(Language),
    /// Whatever is spoken, out of these.
    Detect(Vec<Language>),
}

impl LanguageChoice {
    pub(super) fn languages(&self) -> &[Language] {
        match self {
            LanguageChoice::Fixed(language) => std::slice::from_ref(language),
            LanguageChoice::Detect(among) => among,
        }
    }
}

impl Default for LanguageChoice {
    fn default() -> LanguageChoice {
        LanguageChoice::Fixed(Language::default())
    }
}

/// How to transcribe.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Settings {
    /// Which language to write.
    pub language: LanguageChoice,
    /// The user's own names and rewriting rules.
    pub words: WordList,
}

/// A finished transcription.
#[derive(Clone, Debug)]
pub struct Transcript {
    /// The language most of it is in.
    pub language: Language,
    /// Every word with its times, in seconds from the start. A word that begins with a line break
    /// starts a new line.
    pub words: Vec<Word>,
}

/// Writes down recordings. Keeps its models in memory.
pub struct Recognizer {
    pub(super) engine: Engine,
    pub(super) settings: Settings,
}

impl Recognizer {
    /// Loads the models. Fails if one that is needed is not installed.
    pub fn new(store: &ModelStore, settings: Settings) -> Result<Recognizer> {
        let languages = settings.language.languages();
        if languages.is_empty() {
            return Err(Error::NoModels);
        }
        if let Some(missing) = languages.iter().find(|l| !store.is_ready(**l)) {
            return Err(Error::ModelMissing(*missing));
        }
        Ok(Recognizer { engine: Engine::open(store, languages)?, settings })
    }

    /// Changes the settings. Fails, and gives them back, if the models in memory do not know these languages.
    pub fn change(&mut self, settings: Settings) -> std::result::Result<(), Settings> {
        if self.engine.knows(settings.language.languages()) {
            self.settings = settings;
            Ok(())
        } else {
            Err(settings)
        }
    }

    /// Writes down 16 kHz mono sound. `step` is told how much is done (0 to 1) and may stop it.
    pub fn transcribe(&self, audio: &[f32], step: &mut dyn FnMut(f32) -> ControlFlow<()>) -> Result<Transcript> {
        let main = self.main_language(audio);
        let pieces = pieces(&self.speech(audio, main), audio.len());
        let mut words = self.read_all(audio, &pieces, step)?;
        for i in 1..words.len() {
            if words[i].start - words[i - 1].end >= NEW_LINE {
                words[i].text.insert(0, '\n');
            }
        }
        let spoken = |language| pieces.iter().filter(|p| p.language == language).map(|p| p.samples.len()).sum::<usize>();
        let most = self.settings.language.languages().iter().copied().max_by_key(|l| (spoken(*l), *l == main));
        Ok(Transcript { language: most.unwrap_or(main), words: self.settings.words.apply(words) })
    }

    /// The language of the recording as a whole.
    fn main_language(&self, audio: &[f32]) -> Language {
        match &self.settings.language {
            LanguageChoice::Fixed(language) => *language,
            LanguageChoice::Detect(among) => self.engine.detect(audio, among).map_or(among[0], |(language, _)| language),
        }
    }

    /// Every stretch of speech with its language: the main one, unless another is clearly heard.
    fn speech(&self, audio: &[f32], main: Language) -> Vec<Piece> {
        let mut speech: Vec<Piece> = Vec::new();
        for samples in self.engine.speech(audio) {
            let language = match &self.settings.language {
                LanguageChoice::Detect(among) if samples.len() >= TELLING => {
                    self.engine.detect(&audio[samples.clone()], among).filter(|(_, sure)| *sure >= SURE).map_or(main, |(heard, _)| heard)
                }
                _ => main,
            };
            speech.push(Piece { samples, language });
        }
        speech
    }

    /// Reads the pieces side by side and puts their words in order.
    fn read_all(&self, audio: &[f32], pieces: &[Piece], step: &mut dyn FnMut(f32) -> ControlFlow<()>) -> Result<Vec<Word>> {
        let phrases = self.settings.words.phrases();
        let read = |piece: &Piece| {
            let mut words = self.engine.read(&audio[piece.samples.clone()], piece.language, &phrases)?;
            let offset = piece.samples.start as f32 / SAMPLE_RATE as f32;
            for word in &mut words {
                word.start += offset;
                word.end += offset;
            }
            Ok(words)
        };
        let next = AtomicUsize::new(0);
        let (sender, results) = mpsc::channel();
        thread::scope(|scope| {
            for _ in 0..self.engine.threads().min(pieces.len()) {
                let (sender, next, read) = (sender.clone(), &next, &read);
                scope.spawn(move || {
                    loop {
                        let i = next.fetch_add(1, Relaxed);
                        let Some(piece) = pieces.get(i) else { break };
                        // nobody listens any more after an error or a stop
                        if sender.send((i, read(piece))).is_err() {
                            break;
                        }
                    }
                });
            }
            drop(sender);
            let mut found = vec![Vec::new(); pieces.len()];
            let mut done = 0;
            for (i, words) in results {
                found[i] = words?;
                done += pieces[i].samples.len();
                if step(done as f32 / audio.len() as f32).is_break() {
                    return Err(Error::Cancelled);
                }
            }
            Ok(found.concat())
        })
    }
}

/// Part of a recording in one language.
#[derive(Clone, Debug, PartialEq)]
struct Piece {
    samples: Range<usize>,
    language: Language,
}

/// Cuts a recording of `end` samples in the middle of its pauses and where the language changes.
fn pieces(speech: &[Piece], end: usize) -> Vec<Piece> {
    let mut pieces: Vec<Piece> = Vec::new();
    let mut spoken = 0..0; // from the first to the last sound of the piece at hand
    for Piece { samples, language } in speech.iter().cloned() {
        let pause = samples.start - spoken.end;
        let mut start = 0;
        if let Some(last) = pieces.last_mut() {
            let close = pause < PAUSE || (spoken.len() < SHORT && pause < LONG_PAUSE);
            if language == last.language && close && samples.end - spoken.start <= LONGEST {
                spoken.end = samples.end;
                continue;
            }
            start = spoken.end + pause / 2;
            last.samples.end = start;
        }
        pieces.push(Piece { samples: start..end, language });
        spoken = samples;
    }
    pieces
}

#[cfg(test)]
mod tests {
    use super::*;
    use Language::{English, Sorani};

    /// Pieces from and to these tenths of a second.
    fn tenths(stretches: &[(usize, usize, Language)]) -> Vec<Piece> {
        stretches.iter().map(|&(from, to, language)| Piece { samples: from * SAMPLE_RATE / 10..to * SAMPLE_RATE / 10, language }).collect()
    }

    fn cut(stretches: &[(usize, usize, Language)], end: usize) -> Vec<Piece> {
        pieces(&tenths(stretches), end * SAMPLE_RATE / 10)
    }

    #[test]
    fn cuts_are_in_the_middle_of_pauses_and_lose_nothing() {
        assert_eq!(cut(&[(10, 50, Sorani), (60, 100, Sorani)], 120), tenths(&[(0, 55, Sorani), (55, 120, Sorani)]));
        assert_eq!(cut(&[], 120), []);
    }

    #[test]
    fn a_breath_does_not_cut_until_the_piece_is_long() {
        assert_eq!(cut(&[(0, 70, Sorani), (72, 140, Sorani)], 140), tenths(&[(0, 140, Sorani)]));
        assert_eq!(cut(&[(0, 100, Sorani), (102, 160, Sorani)], 160), tenths(&[(0, 101, Sorani), (101, 160, Sorani)]));
    }

    #[test]
    fn a_lone_word_stays_with_what_follows() {
        assert_eq!(cut(&[(0, 5, Sorani), (15, 60, Sorani)], 60), tenths(&[(0, 60, Sorani)]));
        assert_eq!(cut(&[(0, 5, Sorani), (25, 60, Sorani)], 60), tenths(&[(0, 15, Sorani), (15, 60, Sorani)]));
    }

    #[test]
    fn a_change_of_language_always_cuts() {
        assert_eq!(cut(&[(0, 5, Sorani), (7, 30, English)], 30), tenths(&[(0, 6, Sorani), (6, 30, English)]));
    }

    #[test]
    fn a_missing_model_is_named() {
        let dir = tempfile::tempdir().unwrap();
        let store = ModelStore::new(dir.path());
        let open = |language| Recognizer::new(&store, Settings { language, ..Settings::default() }).err();
        assert!(matches!(open(LanguageChoice::default()), Some(Error::ModelMissing(Sorani))));
        assert!(matches!(open(LanguageChoice::Detect(vec![])), Some(Error::NoModels)));
    }
}
