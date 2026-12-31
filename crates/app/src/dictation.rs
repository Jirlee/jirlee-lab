//! What happens between the talk key and the finished text.

use std::cell::{Cell, RefCell};
use std::f32::consts::TAU;
use std::mem;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use jirlee_core::Language;
use jirlee_core::dictation::{Action, Talk};
use jirlee_core::models::ModelStore;
use jirlee_core::preferences::Preferences;
use jirlee_core::recognition::LiveText;
use jirlee_platform::microphone::Found;
use jirlee_platform::{Error, Key, Keyboard};
use slint::{Global as _, Model as _, ModelRc, VecModel};

use crate::app::{self, App};
use crate::saving;
use crate::ui::{self, Microphone, Page, Said, Stage, Trouble};
use crate::work::dictation::{Dictations, Failure, Report, Running};
use crate::work::pasting::{self, Pasting};

/// How much of a sound is still seen at the next moment.
const FADE: f32 = 0.75;
/// How often the voice swings the microphone to and fro in a second.
const SWINGS: f32 = 3.7;
/// How many moments the rings of sound look back.
const MOMENTS: usize = 5;
/// Nobody speaks as softly as this (from 0 to 1). A microphone that brings no more is not the right one.
const TOO_QUIET: f32 = 0.1;
/// How long somebody may think before saying the first word.
const PATIENCE: Duration = Duration::from_secs(3);

/// The dictation that runs, if any, and what is needed to begin one.
pub struct Dictation {
    worker: RefCell<Dictations>,
    keyboard: Option<Arc<Keyboard>>,
    pasting: Option<Pasting>,
    talk: RefCell<Talk>,
    running: RefCell<Option<Running>>,
    /// The user has finished; only the last words are missing.
    finishing: Cell<bool>,
    levels: Rc<VecModel<f32>>,
    /// The loudest moment of this dictation.
    loudest: Cell<f32>,
}

impl Dictation {
    pub fn new(store: &ModelStore, preferences: &Preferences) -> Dictation {
        let heard = |key| app::later(move |app| app.dictation.key(app, key));
        let keyboard = Keyboard::watch(preferences.talk_key, heard);
        // the button and `jirlee-lab toggle` still work without it
        let keyboard = keyboard.inspect_err(|e| eprintln!("jirlee-lab: the talk key does not work: {e}")).ok().map(Arc::new);
        let not_pasted = |trouble| app::later(move |app| app.dictation.not_pasted(app, trouble));
        Dictation {
            worker: RefCell::new(Dictations::new(store.clone(), |id, report| app::later(move |app| app.dictation.report(app, id, report)))),
            pasting: keyboard.clone().map(|keyboard| Pasting::new(keyboard, not_pasted)),
            keyboard,
            talk: RefCell::new(Talk::new(preferences.talk_mode)),
            running: RefCell::default(),
            finishing: Cell::default(),
            levels: Rc::new(VecModel::from(vec![0.0; MOMENTS])),
            loudest: Cell::default(),
        }
    }

    pub fn connect(&self, app: &App) {
        let page = ui::Dictation::get(&app.window);
        page.set_speech(ui::index(app.preferences.borrow().speech));
        page.set_levels(ModelRc::from(Rc::clone(&self.levels)));
        app.panel.set_levels(&self.levels);
        page.on_toggle(|| app::with(|app| app.dictation.toggle(app)));
        page.on_get_model(|| app::with(|app| app.languages.start(app, app.preferences.borrow().speech)));
        page.on_stop_model(|| app::with(|app| app.languages.stop(app)));
        page.set_first(!app.preferences.borrow().has_dictated);
        page.on_copy(|text| app::with(|app| app.copy(&text)));
        page.on_save(|paper| {
            app::with(|app| {
                let page = ui::Dictation::get(&app.window);
                saving::save(app, paper, ui::language(page.get_speech()), vec![page.get_practice().into()]);
            });
        });
        page.on_clear(|| {
            app::with(|app| {
                let page = ui::Dictation::get(&app.window);
                let text = page.get_practice();
                page.set_practice("".into());
                if !text.is_empty() {
                    // what has been written since then stays behind it
                    app.toast.offer(app, Said::Deleted, move |app| {
                        let since = ui::Dictation::get(&app.window).get_practice();
                        ui::Dictation::get(&app.window).set_practice(text);
                        keep(app, &since);
                    });
                }
            });
        });
        app.panel.on_other_language(|| app::with(|app| app.dictation.speak_another(app)));
        page.on_choose(|language| app::with(|app| app.dictation.speak(app, language)));
    }

    /// Expects this language from now on, in dictations and in recordings. One that is going on is read
    /// again from its beginning.
    pub fn speak(&self, app: &App, language: i32) {
        let new = ui::language(language);
        let mut has_changed = false;
        app.prefer(|p| has_changed = mem::replace(&mut p.speech, new) != new);
        if let Some(running) = self.running.borrow().as_ref().filter(|_| has_changed && !self.finishing.get() && app.store.is_ready(new)) {
            running.speak(new);
            app.panel.speak(new);
        }
        ui::Dictation::get(&app.window).set_speech(language);
        app.files.speak(app, language);
        self.apply(app);
        app.languages.refresh(app);
    }

    /// Goes on in the next language that is installed.
    fn speak_another(&self, app: &App) {
        if let Some(other) = other_language(app) {
            self.speak(app, ui::index(other));
        }
    }

    /// Throws away what was said last, and what is being said.
    pub fn forget(&self, app: &App) {
        self.cancel(app);
        app.panel.show_text(&LiveText::default());
        ui::Dictation::get(&app.window).set_practice("".into());
    }

    /// Leaves everything as it was before the app came.
    pub fn close(&self, app: &App) {
        self.cancel(app);
        self.worker.borrow_mut().end();
    }

    /// Follows the preferences and the installed models.
    pub fn apply(&self, app: &App) {
        let preferences = app.preferences.borrow();
        ui::Dictation::get(&app.window).set_ready(app.store.is_ready(preferences.speech));
        self.talk.borrow_mut().set_mode(preferences.talk_mode);
        self.with_keyboard(|keyboard| keyboard.set_talk_key(preferences.talk_key));
    }

    /// Asks something of the keyboard, if it works.
    pub fn with_keyboard(&self, act: impl FnOnce(&Keyboard) -> jirlee_platform::Result<()>) {
        if let Some(Err(e)) = self.keyboard.as_deref().map(act) {
            eprintln!("jirlee-lab: {e}");
        }
    }

    pub fn show_microphone(&self, app: &App, found: &jirlee_platform::Result<Found>) {
        let page = ui::Dictation::get(&app.window);
        ui::Settings::get(&app.window).set_microphone(found.as_ref().map(|f| f.name.as_str().into()).unwrap_or_default());
        page.set_microphone(match found {
            Ok(Found { muted: true, .. }) => Microphone::Muted,
            Ok(_) => Microphone::Ready,
            Err(Error::NoMicrophone) => Microphone::Missing,
            Err(Error::NoSoundServer) => Microphone::NoServer,
            Err(_) => Microphone::Refused,
        });
    }

    fn key(&self, app: &App, key: Key) {
        let now = Instant::now();
        let action = match key {
            Key::TalkDown => self.talk.borrow_mut().press(now),
            Key::TalkUp => self.talk.borrow_mut().release(now),
            // afterwards it belongs to the other windows again
            Key::Escape if self.running.borrow().is_some() && !self.finishing.get() => Some(Action::Cancel),
            Key::Print => {
                app.privacy.print_key(app);
                self.talk.borrow_mut().other_key()
            }
            Key::Escape | Key::Other => self.talk.borrow_mut().other_key(),
        };
        match action {
            Some(Action::Start) => self.start(app),
            Some(Action::Finish) => self.finish(app),
            Some(Action::Cancel) => self.cancel(app),
            None => {}
        }
    }

    /// Begins or finishes, for buttons and commands.
    pub fn toggle(&self, app: &App) {
        if self.running.borrow().is_some() && !self.finishing.get() {
            self.finish(app);
        } else {
            self.start(app);
            self.talk.borrow_mut().set_listening(self.running.borrow().is_some());
        }
    }

    fn start(&self, app: &App) {
        let (language, hush) = (app.preferences.borrow().speech, app.preferences.borrow().hush);
        if !app.store.is_ready(language) {
            self.talk.borrow_mut().set_listening(false);
            // it offers to download the model
            app.show_page(Page::Dictation);
            return;
        }
        // one that is still writing its last words goes on; its text arrives before this one's
        *self.running.borrow_mut() = Some(self.worker.borrow_mut().start(language, app.words.borrow().clone(), hush));
        self.finishing.set(false);
        self.levels.set_vec(vec![0.0; MOMENTS]);
        self.loudest.set(0.0);
        self.take_escape(true);
        app.panel.veil(app.privacy.hides_words(app));
        app.panel.open(language, other_language(app).is_some());
        app.privacy.guard(app);
        self.show_listening(app, true);
    }

    /// Stops listening and writes the text.
    pub fn finish(&self, app: &App) {
        if let Some(running) = &*self.running.borrow() {
            running.finish();
            self.finishing.set(true);
            app.panel.show_stage(Stage::Writing);
        }
        self.talk.borrow_mut().set_listening(false);
        self.take_escape(false);
        self.show_listening(app, false);
    }

    /// Stops listening and forgets it.
    pub fn cancel(&self, app: &App) {
        if let Some(running) = self.running.borrow_mut().take() {
            running.cancel();
            app.panel.vanish();
        }
        self.talk.borrow_mut().set_listening(false);
        self.take_escape(false);
        self.show_listening(app, false);
    }

    fn take_escape(&self, take: bool) {
        self.with_keyboard(|keyboard| keyboard.take_escape(take));
    }

    #[expect(clippy::unused_self, reason = "belongs to the others")]
    fn show_listening(&self, app: &App, listening: bool) {
        ui::Dictation::get(&app.window).set_listening(listening);
        if let Some(tray) = &app.tray {
            tray.set_listening(listening);
        }
    }

    fn report(&self, app: &App, id: u64, report: Report) {
        let current = self.running.borrow().as_ref().is_some_and(|r| r.id == id);
        match report {
            // the last words of the dictation before this one
            Report::Finished(language, text) if !current => {
                if !text.is_empty() {
                    // the panel belongs to the next dictation already
                    let _ = self.deliver(app, language, &text);
                }
            }
            _ if !current => {}
            Report::Listening(_) if self.finishing.get() => {}
            Report::Listening(microphone) => app.panel.listen(&microphone),
            Report::Level(level, since) => {
                self.loudest.set(self.loudest.get().max(level));
                app.panel.set_quiet(self.loudest.get() < TOO_QUIET && since > PATIENCE);
                let last = self.levels.row_data(0).unwrap_or_default();
                self.levels.remove(self.levels.row_count() - 1);
                let level = level.max(last * FADE);
                self.levels.insert(0, level);
                let swing = level * (since.as_secs_f32() * SWINGS * TAU).sin();
                ui::Dictation::get(&app.window).set_swing(swing);
                app.panel.swing(swing);
                app.panel.show_clock(&clock(since, app));
            }
            // the last words in the language before it was changed
            Report::Text(language, _) if language != app.preferences.borrow().speech => {}
            Report::Text(_, text) => {
                app.panel.show_text(&text);
                if !self.finishing.get() {
                    // it may have been reading everything again
                    app.panel.show_stage(Stage::Listening);
                }
            }
            Report::Finished(language, text) => {
                self.end(app);
                if text.is_empty() {
                    app.panel.close(Stage::Nothing);
                } else {
                    let result = self.deliver(app, language, &text);
                    app.panel.show_text(&LiveText { settled: text, open: String::new() });
                    show_result(app, result);
                }
            }
            Report::Failed(failure) => {
                self.end(app);
                app.panel.fail(trouble(&failure));
                // a model may have turned out to be missing
                app.apply_preferences();
            }
        }
    }

    /// Nothing runs any more, whoever ended it.
    fn end(&self, app: &App) {
        *self.running.borrow_mut() = None;
        if !self.finishing.replace(false) {
            // it ended by itself: the microphone was unplugged
            self.talk.borrow_mut().set_listening(false);
            self.take_escape(false);
            self.show_listening(app, false);
        }
    }

    /// Puts the text where it belongs.
    fn deliver(&self, app: &App, language: Language, text: &str) -> Result<Stage, Trouble> {
        app.history.add(app, language, text);
        if !app.preferences.borrow().has_dictated {
            app.prefer(|p| p.has_dictated = true);
            ui::Dictation::get(&app.window).set_first(false);
        }
        if app.is_in_front() {
            self.practise(app, text);
            return Ok(Stage::Done);
        }
        if let Some(pasting) = self.pasting.as_ref().filter(|_| app.preferences.borrow().paste) {
            // the next dictation goes on after a space
            pasting.add(format!("{text} "));
            return Ok(Stage::Done);
        }
        app.clipboard(|c| c.copy(text)).map(|()| Stage::Copied).map_err(|e| {
            eprintln!("jirlee-lab: {e}");
            keep(app, text);
            Trouble::Clipboard
        })
    }

    /// Tells the user where a text is that did not get to the cursor.
    fn not_pasted(&self, app: &App, trouble: pasting::Trouble) {
        let result = match trouble {
            pasting::Trouble::OnlyCopied(e) => {
                eprintln!("jirlee-lab: {e}");
                Ok(Stage::Copied)
            }
            pasting::Trouble::Lost(e, text) => {
                eprintln!("jirlee-lab: {e}");
                keep(app, text.trim_end());
                Err(Trouble::Clipboard)
            }
        };
        // the panel belongs to the next dictation if there is one
        if self.running.borrow().is_none() {
            show_result(app, result);
        }
    }

    /// Writes where the cursor is in this window, or into the practice box.
    #[expect(clippy::unused_self, reason = "belongs to the others")]
    fn practise(&self, app: &App, text: &str) {
        if app.window.get_writing() && app.clipboard(|c| c.copy(&format!("{text} "))).is_ok() {
            app.window.invoke_paste();
        } else {
            keep(app, text);
        }
    }
}

/// Adds a text to the practice box, where it can be found whatever else goes wrong.
fn keep(app: &App, text: &str) {
    if text.is_empty() {
        return;
    }
    let page = ui::Dictation::get(&app.window);
    let mut all = page.get_practice().to_string();
    if !all.is_empty() && !all.ends_with(char::is_whitespace) {
        all.push(' ');
    }
    all.push_str(text);
    page.set_practice(all.into());
}

/// The next language after the one that is spoken, out of those that are installed.
fn other_language(app: &App) -> Option<Language> {
    let now = app.preferences.borrow().speech;
    let after = Language::ALL.into_iter().cycle().skip_while(|l| *l != now).skip(1);
    after.take(Language::ALL.len() - 1).find(|l| app.store.is_ready(*l))
}

fn show_result(app: &App, result: Result<Stage, Trouble>) {
    match result {
        Ok(stage) => app.panel.close(stage),
        Err(trouble) => app.panel.fail(trouble),
    }
}

/// Minutes and seconds.
fn clock(time: Duration, app: &App) -> String {
    let seconds = time.as_secs();
    app.language().number(format!("{}:{:02}", seconds / 60, seconds % 60))
}

/// What to tell the user. The log gets the details.
fn trouble(failure: &Failure) -> Trouble {
    match failure {
        Failure::Microphone(e) => eprintln!("jirlee-lab: {e}"),
        Failure::Recognizer(e) => eprintln!("jirlee-lab: {e}"),
    }
    match failure {
        Failure::Microphone(Error::NoMicrophone) => Trouble::NoMicrophone,
        Failure::Microphone(Error::NoSoundServer) => Trouble::NoSound,
        Failure::Microphone(_) => Trouble::Microphone,
        Failure::Recognizer(_) => Trouble::Model,
    }
}
