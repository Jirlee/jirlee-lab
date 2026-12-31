//! The page with earlier dictations.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use jirlee_core::history::{Entry, History as Store};
use jirlee_core::text::mentions;
use jirlee_core::{Error, Language, paths};
use jirlee_platform::secrets;
use slint::{ComponentHandle as _, Global as _, Model as _, ModelRc, VecModel};

use crate::app::{self, App};
use crate::saving;
use crate::ui::{self, Age, KeyPlace, Lock, Paper, Said};

/// Earlier dictations, in the file and on the page.
pub struct History {
    store: RefCell<Store>,
    rows: Rc<VecModel<ui::Entry>>,
    /// The latest attempt to get the key. The answers to earlier ones do not count.
    attempt: Cell<u64>,
    /// The user has been asked for the password once. More often would be a nuisance.
    has_asked: Cell<bool>,
}

impl History {
    pub fn new() -> History {
        History { store: RefCell::new(Store::new(paths::history_file())), rows: Rc::default(), attempt: Cell::default(), has_asked: Cell::default() }
    }

    pub fn connect(&self, app: &App) {
        let page = ui::History::get(&app.window);
        page.set_entries(ModelRc::from(Rc::clone(&self.rows)));
        page.on_copy(|index| {
            app::with(|app| {
                let text = app.history.store.borrow().entries().get(index.cast_unsigned() as usize).map(|e| e.text.clone());
                app.copy(&text.unwrap_or_default());
            });
        });
        page.on_correct(|index| {
            app::with(|app| {
                let entry = app.history.store.borrow().entries().get(index.cast_unsigned() as usize).cloned();
                entry.into_iter().for_each(|entry| app.correction.open(app, entry));
            });
        });
        page.on_star(|index| app::with(|app| app.history.change(app, |store| store.star(index.cast_unsigned() as usize))));
        page.on_remove(|index| app::with(|app| app.history.forget(app, |store| store.remove(index.cast_unsigned() as usize))));
        page.on_clear(|| app::with(|app| app.history.forget(app, Store::clear)));
        page.on_search(|| app::with(|app| app.history.refresh(app)));
        page.on_save_all(|paper| app::with(|app| app.history.save_all(app, paper)));
        page.on_save(|index, paper| {
            app::with(|app| {
                let entry = app.history.store.borrow().entries().get(index.cast_unsigned() as usize).cloned();
                entry.into_iter().for_each(|entry| saving::save(app, paper, entry.language, vec![entry.text]));
            });
        });
        page.on_unlock(|| app::with(|app| app.history.fetch_key(true)));
        page.on_begin_again(|| app::with(|app| app.history.erase(app)));
        if app.preferences.borrow().history || self.store.borrow().has_file() {
            self.fetch_key(false);
        }
        page.on_opened(|| {
            app::with(|app| {
                let page = ui::History::get(&app.window);
                page.set_wanted("".into());
                page.set_only_starred(false);
                // the ages have changed since the page was last open
                app.history.refresh(app);
            });
        });
    }

    /// Remembers a dictation, if the user wants that.
    pub fn add(&self, app: &App, language: Language, text: &str) {
        if app.preferences.borrow().history {
            self.change(app, |store| store.add(language, text.to_owned()));
            if self.store.borrow().is_locked() {
                // a question for the password would now take the cursor away from where the text goes
                self.fetch_key(false);
            }
        }
    }

    /// Lets the desktop ask for the password if it is needed, but only once by itself.
    pub fn ask_once(&self, app: &App) {
        if ui::History::get(&app.window).get_lock() == Lock::Locked && !self.has_asked.replace(true) {
            self.fetch_key(true);
        }
    }

    /// Gets the key. That may take as long as the user needs to type a password, so another thread does it.
    fn fetch_key(&self, ask: bool) {
        self.attempt.set(self.attempt.get() + 1);
        let (attempt, may_create) = (self.attempt.get(), !self.store.borrow().is_sealed());
        thread::spawn(move || {
            let found = secrets::key(ask, may_create);
            app::later(move |app| {
                if app.history.attempt.get() == attempt {
                    app.history.unlock(app, found);
                }
            });
        });
    }

    fn unlock(&self, app: &App, found: jirlee_platform::Result<Option<secrets::Found>>) {
        let page = ui::History::get(&app.window);
        let lock = match found {
            Ok(None) => Lock::Lost,
            Ok(Some(found)) => match self.store.borrow_mut().unlock(found.key) {
                Err(Error::OtherKey) => Lock::Lost,
                result => {
                    if let Err(e) = result {
                        eprintln!("jirlee-lab: {e}");
                    }
                    ui::Settings::get(&app.window).set_key_place(match found.place {
                        secrets::Place::PasswordStore => KeyPlace::PasswordStore,
                        secrets::Place::File => KeyPlace::File,
                    });
                    Lock::Open
                }
            },
            Err(e) => {
                eprintln!("jirlee-lab: {e}");
                Lock::Locked
            }
        };
        page.set_lock(lock);
        if app.window.window().is_visible() {
            self.ask_once(app);
        }
        self.refresh(app);
    }

    /// Deletes everything together with the key, and goes on with a new one.
    pub fn erase(&self, app: &App) {
        // an answer that is still on its way would bring the old key back
        self.attempt.set(self.attempt.get() + 1);
        let erased = self.store.borrow_mut().erase().inspect_err(|e| eprintln!("jirlee-lab: {e}"));
        thread::spawn(|| {
            // without the file it is a key to nothing
            if let Err(e) = secrets::forget_key() {
                eprintln!("jirlee-lab: {e}");
            }
            app::later(|app| {
                if app.preferences.borrow().history {
                    app.history.fetch_key(false);
                }
            });
        });
        ui::History::get(&app.window).set_lock(Lock::Open);
        // this also throws away what could have been taken back
        app.toast.say(app, if erased.is_ok() { Said::Deleted } else { Said::NotDeleted });
        self.refresh(app);
    }

    /// Gives a dictation another text.
    pub fn correct(&self, app: &App, entry: &Entry, text: &str) {
        self.change(app, |store| store.correct(entry, text));
    }

    fn change(&self, app: &App, change: impl FnOnce(&mut Store) -> jirlee_core::Result<()>) {
        if let Err(e) = change(&mut self.store.borrow_mut()) {
            eprintln!("jirlee-lab: {e}");
        }
        self.refresh(app);
    }

    /// Forgets something, which can be taken back for a moment.
    fn forget(&self, app: &App, forget: impl FnOnce(&mut Store) -> jirlee_core::Result<Vec<Entry>>) {
        let forgotten = forget(&mut self.store.borrow_mut());
        match forgotten {
            Ok(forgotten) if forgotten.is_empty() => {}
            Ok(forgotten) => app.toast.offer(app, Said::Deleted, |app| app.history.change(app, |store| store.restore(forgotten))),
            Err(e) => eprintln!("jirlee-lab: {e}"),
        }
        self.refresh(app);
    }

    /// Saves what the page shows, the oldest first.
    fn save_all(&self, app: &App, paper: Paper) {
        let store = self.store.borrow();
        let shown = self.rows.iter().filter_map(|row| store.entries().get(row.place.cast_unsigned() as usize));
        let mut entries: Vec<&Entry> = shown.collect();
        entries.reverse();
        let language = entries.first().map_or(app.language(), |entry| entry.language);
        saving::save(app, paper, language, entries.into_iter().map(|entry| entry.text.clone()).collect());
    }

    /// Shows what is in the file, or the part of it that the user looks for.
    pub fn refresh(&self, app: &App) {
        let page = ui::History::get(&app.window);
        page.set_kept(app.preferences.borrow().history);
        let (wanted, only_starred) = (page.get_wanted(), page.get_only_starred());
        let store = self.store.borrow();
        page.set_empty(store.entries().is_empty());
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_secs());
        let interface = app.language();
        let entries = store.entries().iter().zip(0..).filter(|(e, _)| (e.starred || !only_starred) && mentions(&e.text, &wanted));
        self.rows.set_vec(entries.map(|(e, place)| row(e, place, now, interface)).collect::<Vec<_>>());
    }
}

fn row(entry: &Entry, place: i32, now: u64, interface: Language) -> ui::Entry {
    let (age, count) = age(now.saturating_sub(entry.time));
    ui::Entry {
        place,
        starred: entry.starred,
        text: entry.text.as_str().into(),
        rtl: entry.language == Language::Sorani,
        language: ui::index(entry.language),
        age,
        count,
        number: interface.number(count).into(),
    }
}

fn age(seconds: u64) -> (Age, i32) {
    let (age, count) = match seconds {
        0..60 => (Age::Now, 0),
        60..3600 => (Age::Minutes, seconds / 60),
        3600..86400 => (Age::Hours, seconds / 3600),
        _ => (Age::Days, seconds / 86400),
    };
    (age, i32::try_from(count).unwrap_or(i32::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ages_are_counted_in_the_largest_unit_that_fits() {
        assert_eq!(
            [0, 59, 60, 3599, 3600, 86399, 86400, 864_000].map(age),
            [(Age::Now, 0), (Age::Now, 0), (Age::Minutes, 1), (Age::Minutes, 59), (Age::Hours, 1), (Age::Hours, 23), (Age::Days, 1), (Age::Days, 10),]
        );
    }
}
