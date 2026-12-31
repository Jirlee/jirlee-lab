//! The loaded model files, and the single steps they can do. What to do with the answers is
//! decided in [`super::recognizer`].

use std::fs;
use std::ops::Range;
use std::thread::available_parallelism;
use std::time::Instant;

use tinyasr::{DEFAULT_BEAM, DEFAULT_CONTEXT_SCORE, Models, Options, Session, Transcription, Word, lid};

use crate::models::{LANGUAGE_DETECTOR, ModelFile, ModelStore, SPEECH_DETECTOR};
use crate::{Error, Language, Result, SAMPLE_RATE};

/// The language detector hears no more than this.
const MOST_HEARD: usize = SAMPLE_RATE * 60;
/// More threads than this were never measured.
const MOST_THREADS: usize = 8;

pub(super) struct Engine {
    detector: lid::Model,
    models: Vec<(ModelFile, Models)>,
    threads: usize,
}

impl Engine {
    /// Loads the detectors and the models of these languages.
    pub fn open(store: &ModelStore, languages: &[Language]) -> Result<Engine> {
        let read = |file: ModelFile| fs::read(store.path(file)).map_err(|_| Error::DetectorMissing(file.name));
        let damaged = |file: ModelFile| move |_| Error::ModelDamaged(file.name.into());
        let threads = available_parallelism().map_or(1, usize::from).min(MOST_THREADS);
        // nobody knows the detectors or could remove one; without the file the next download brings it again
        let useless = |file: ModelFile| {
            move |_| {
                let _ = store.remove(file);
                Error::DetectorMissing(file.name)
            }
        };
        let mut detector = lid::Model::from_bytes(&read(LANGUAGE_DETECTOR)?).map_err(useless(LANGUAGE_DETECTOR))?;
        detector.set_vad(&read(SPEECH_DETECTOR)?).map_err(useless(SPEECH_DETECTOR))?;
        detector.set_threads(threads);

        let mut models: Vec<(ModelFile, Models)> = Vec::new();
        for file in languages.iter().map(|l| ModelFile::of(*l)) {
            if models.iter().any(|(loaded, _)| *loaded == file) {
                continue;
            }
            let mut model = Models::load_file(store.path(file), store.path(SPEECH_DETECTOR)).map_err(damaged(file))?;
            model.set_threads(threads);
            models.push((file, model));
        }
        Ok(Engine { detector, models, threads })
    }

    /// Whether the model of each of these languages is loaded.
    pub fn knows(&self, languages: &[Language]) -> bool {
        languages.iter().all(|l| self.models(*l).is_ok())
    }

    /// How many recordings can be read at once without slowing each other down.
    pub fn threads(&self) -> usize {
        self.threads
    }

    /// Where somebody speaks, in samples.
    pub fn speech(&self, audio: &[f32]) -> Vec<Range<usize>> {
        self.detector.speech_ranges(audio).unwrap_or_default().into_iter().map(|(from, to)| from..to).collect()
    }

    /// Which of these languages is spoken, and how sure that is (0 to 1).
    pub fn detect(&self, audio: &[f32], among: &[Language]) -> Option<(Language, f32)> {
        let codes: Vec<&str> = among.iter().map(|l| l.engine_code()).collect();
        let (code, sure) = self.detector.detect(&audio[..audio.len().min(MOST_HEARD)], &codes)?;
        Some((Language::from_code(&code)?, sure))
    }

    /// Starts to write down sound while it arrives.
    pub fn listen(&self, language: Language, phrases: &[&str]) -> Result<Session<'_>> {
        let started = Instant::now();
        let clock = move || started.elapsed().as_secs_f64();
        // saves a fifth of the processor time while somebody speaks; the final text stays the same
        let options = Options { clock: Some(Box::new(clock)), low_cpu: true, ..Options::default() };
        let mut session = Session::new(self.models(language)?, language.engine_code(), options).map_err(Error::Recognizer)?;
        session.set_context_phrases(phrases, DEFAULT_CONTEXT_SCORE);
        Ok(session)
    }

    fn models(&self, language: Language) -> Result<&Models> {
        let file = ModelFile::of(language);
        self.models.iter().find(|(loaded, _)| *loaded == file).map(|(_, models)| models).ok_or(Error::ModelMissing(language))
    }

    /// Writes down sound in one language, leaning toward `phrases`.
    pub fn read(&self, audio: &[f32], language: Language, phrases: &[&str]) -> Result<Vec<Word>> {
        let mut pass = Transcription::new(self.models(language)?, language.engine_code(), DEFAULT_BEAM).map_err(Error::Recognizer)?;
        pass.set_context_phrases(phrases, DEFAULT_CONTEXT_SCORE);
        pass.push(audio);
        pass.push(&[0.0; SAMPLE_RATE * 2 / 5]); // silence, so the last word is not cut off
        pass.finish();
        Ok(pass.flatten().collect())
    }
}
