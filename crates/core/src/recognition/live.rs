//! Writes down speech while it is being spoken.

use tinyasr::{Event, Word};

use super::join;
use super::recognizer::{Recognizer, Transcript};
use crate::Result;

/// What has been understood so far.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LiveText {
    /// Finished sentences, which will not change.
    pub settled: String,
    /// The sentence being spoken, which still may.
    pub open: String,
}

impl Recognizer {
    /// Writes down 16 kHz mono sound while it arrives, until there is no more. A `None` in it means that
    /// nobody waits for the text any longer; then there is none. `show` is told whenever the text changes.
    /// Of several languages to choose from, the first is used: guessing from the first few words is wrong
    /// too often.
    pub fn listen(&self, sound: impl IntoIterator<Item = Option<Vec<f32>>>, show: &mut dyn FnMut(&LiveText)) -> Result<Option<Transcript>> {
        let language = self.settings.language.languages()[0];
        let mut session = self.engine.listen(language, &self.settings.words.phrases())?;
        let mut settled: Vec<Word> = Vec::new();
        let mut shown = LiveText::default();
        for chunk in sound {
            let Some(chunk) = chunk else { return Ok(None) };
            let mut open = None;
            for event in session.push(&chunk) {
                match event {
                    Event::Commit(words) => {
                        settled.extend(words);
                        open = Some(Vec::new());
                    }
                    Event::Partial { open: decoded, tail } => open = Some([decoded, tail].concat()),
                    Event::Replace(words) => settled = words,
                    Event::Eou { .. } => {}
                }
            }
            let Some(open) = open else { continue };
            let text = LiveText { settled: self.text(&settled), open: self.text(&open) };
            if text != shown {
                show(&text);
                shown = text;
            }
        }
        for event in session.finish() {
            match event {
                Event::Commit(words) => settled.extend(words),
                Event::Replace(words) => settled = words,
                _ => {}
            }
        }
        Ok(Some(Transcript { language, words: self.settings.words.apply(settled) }))
    }

    /// The words as the user wants them written.
    fn text(&self, words: &[Word]) -> String {
        join(&self.settings.words.apply(words.to_vec()))
    }
}
