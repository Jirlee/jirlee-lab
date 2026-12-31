//! Corrects a dictation in the history, and learns from it.

use std::cell::RefCell;
use std::rc::Rc;

use jirlee_core::history::Entry;
use jirlee_core::text::{Correction as Lesson, WordList, corrections};
use slint::{Global as _, Model as _, ModelRc, VecModel};

use crate::app::{self, App};
use crate::pages::settings;
use crate::ui::{self, Change, Said};

/// The dictation that is being corrected.
#[derive(Default)]
pub struct Correction {
    entry: RefCell<Option<Entry>>,
    changes: Rc<VecModel<Change>>,
}

impl Correction {
    pub fn connect(&self, app: &App) {
        let page = ui::Correction::get(&app.window);
        page.set_changes(ModelRc::from(Rc::clone(&self.changes)));
        page.on_edited(|| app::with(|app| app.correction.compare(app)));
        page.on_keep(|index, kept| {
            app::with(|app| {
                let (changes, index) = (&app.correction.changes, index.cast_unsigned() as usize);
                if let Some(change) = changes.row_data(index) {
                    changes.set_row_data(index, Change { kept, ..change });
                }
            });
        });
        page.on_save(|| app::with(|app| app.correction.save(app)));
    }

    /// Opens a dictation for its correction.
    pub fn open(&self, app: &App, entry: Entry) {
        let page = ui::Correction::get(&app.window);
        page.set_language(ui::index(entry.language));
        page.set_text(entry.text.as_str().into());
        page.set_open(true);
        self.changes.clear();
        *self.entry.borrow_mut() = Some(entry);
    }

    /// Closes without saving, and keeps nothing.
    pub fn forget(&self, app: &App) {
        let page = ui::Correction::get(&app.window);
        page.set_open(false);
        page.set_text("".into());
        self.changes.clear();
        *self.entry.borrow_mut() = None;
    }

    /// Shows which words are different now.
    fn compare(&self, app: &App) {
        let entry = self.entry.borrow();
        let Some(entry) = &*entry else { return };
        let old: Vec<Change> = self.changes.iter().collect();
        let new = corrections(&entry.text, &ui::Correction::get(&app.window).get_text()).into_iter().map(|c| {
            let mut change = Change { heard: c.heard.into(), written: c.written.into(), kept: false };
            change.kept = old.iter().any(|o| o.kept && o.heard == change.heard && o.written == change.written);
            change
        });
        self.changes.set_vec(new.collect::<Vec<_>>());
    }

    fn save(&self, app: &App) {
        let page = ui::Correction::get(&app.window);
        page.set_open(false);
        let Some(entry) = self.entry.take() else { return };
        let text = page.get_text();
        if text.trim().is_empty() {
            // to delete it there is another button
            return;
        }
        app.history.correct(app, &entry, text.trim());
        let lessons: Vec<Lesson> =
            self.changes.iter().filter(|c| c.kept).map(|c| Lesson { heard: c.heard.to_string(), written: c.written.to_string() }).collect();
        if !lessons.is_empty() {
            let words = ui::Settings::get(&app.window);
            words.set_words(lessons.iter().fold(words.get_words().to_string(), |list, lesson| WordList::with(&list, lesson)).into());
            settings::save_words(app);
        }
        app.toast.say(app, if lessons.is_empty() { Said::Saved } else { Said::Learned });
    }
}
