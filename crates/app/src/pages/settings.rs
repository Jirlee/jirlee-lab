//! The page with the settings. Every change counts at once.

use std::cell::{Cell, RefCell};
use std::fs;
use std::time::Duration;

use jirlee_core::dictation::{TalkKey, TalkMode};
use jirlee_core::preferences::{Appearance, WordsOnScreen};
use jirlee_core::text::WordList;
use jirlee_core::{files, paths};
use jirlee_platform::autostart;
use slint::{Global as _, Timer, TimerMode};

use crate::app::{self, App};
use crate::ui::{self, Hearing, at};
use crate::work::trial::Trial;

const APPEARANCES: [Appearance; 3] = [Appearance::System, Appearance::Light, Appearance::Dark];
const WORDS: [WordsOnScreen; 3] = [WordsOnScreen::Always, WordsOnScreen::UntilScreenshot, WordsOnScreen::Never];
const MODES: [TalkMode; 3] = [TalkMode::TapOrHold, TalkMode::Hold, TalkMode::Tap];

/// As loud as somebody who speaks into the microphone, from 0 to 1.
const VOICE: f32 = 0.35;
/// How much of a sound is still seen at the next moment.
const FADE: f32 = 0.8;
/// After this many moments without a voice something is wrong: about four seconds.
const PATIENCE: u32 = 100;

/// Whether the microphone hears the user.
#[derive(Default)]
pub struct MicrophoneTrial {
    trial: RefCell<Option<Trial>>,
    next: Cell<u64>,
    silent_for: Cell<u32>,
}

impl MicrophoneTrial {
    /// Begins to listen, or stops.
    fn toggle(&self, app: &App) {
        let page = ui::Settings::get(&app.window);
        let is_new = self.trial.take().is_none();
        page.set_trying(is_new);
        if is_new {
            page.set_level(0.0);
            page.set_hearing(Hearing::Waiting);
            self.silent_for.set(0);
            let id = self.next.replace(self.next.get() + 1);
            *self.trial.borrow_mut() = Some(Trial::start(id, |id, level| app::later(move |app| app.trial.report(app, id, level))));
        }
    }

    /// Stops, because nobody looks at it any more.
    pub fn stop(&self, app: &App) {
        self.trial.take();
        ui::Settings::get(&app.window).set_trying(false);
    }

    fn report(&self, app: &App, id: u64, level: Option<f32>) {
        if self.trial.borrow().as_ref().is_none_or(|t| t.id != id) {
            return;
        }
        let page = ui::Settings::get(&app.window);
        let Some(level) = level else {
            self.trial.take();
            page.set_trying(false);
            return;
        };
        page.set_level(level.max(page.get_level() * FADE));
        self.silent_for.set(self.silent_for.get() + 1);
        if level >= VOICE {
            page.set_hearing(Hearing::Good);
        } else if page.get_hearing() == Hearing::Waiting && self.silent_for.get() > PATIENCE {
            page.set_hearing(Hearing::Nothing);
        }
    }
}

/// Fills the page and listens to it.
pub fn connect(app: &App, words: &str) {
    let page = ui::Settings::get(&app.window);
    let preferences = app.preferences.borrow().clone();
    page.set_interface(ui::index(preferences.interface));
    page.set_appearance(place(&APPEARANCES, preferences.appearance));
    page.set_key(place(&TalkKey::ALL, preferences.talk_key));
    page.set_mode(place(&MODES, preferences.talk_mode));
    page.set_paste(preferences.paste);
    page.set_hush(preferences.hush);
    page.set_history(preferences.history);
    page.set_words_on_screen(place(&WORDS, preferences.words_on_screen));
    page.set_autostart(autostart::is_enabled());
    page.set_words(words.into());
    page.set_desktop_keys(jirlee_platform::is_wayland());
    page.set_version(env!("CARGO_PKG_VERSION").into());
    page.on_changed(|| app::with(changed));
    page.on_quit(|| app::with(App::quit));
    page.on_left(|| app::with(|app| app.trial.stop(app)));
    page.on_try_microphone(|| app::with(|app| app.trial.toggle(app)));
    ui::Jirlee::get(&app.window).on_visit(|address| {
        if let Err(e) = jirlee_platform::files::open(address.as_str()) {
            eprintln!("jirlee-lab: {e}");
        }
    });
    page.on_set_autostart(|on| {
        if let Err(e) = autostart::set(on) {
            eprintln!("jirlee-lab: {e}");
            app::with(|app| ui::Settings::get(&app.window).set_autostart(autostart::is_enabled()));
        }
    });
    let pause = Timer::default();
    page.on_words_edited(move |_| {
        // not at every letter
        pause.start(TimerMode::SingleShot, Duration::from_millis(600), || app::with(save_words));
    });
}

/// Speaks and expects one language from now on.
pub fn choose_language(app: &App, language: i32) {
    ui::Settings::get(&app.window).set_interface(language);
    app.dictation.speak(app, language);
    changed(app);
}

fn place<T: PartialEq>(list: &[T], value: T) -> i32 {
    list.iter().position(|v| *v == value).map_or(0, |i| i as i32)
}

fn changed(app: &App) {
    let page = ui::Settings::get(&app.window);
    app.prefer(|p| {
        p.interface = ui::language(page.get_interface());
        p.appearance = at(&APPEARANCES, page.get_appearance());
        p.talk_key = at(&TalkKey::ALL, page.get_key());
        p.talk_mode = at(&MODES, page.get_mode());
        p.paste = page.get_paste();
        p.hush = page.get_hush();
        p.history = page.get_history();
        p.words_on_screen = at(&WORDS, page.get_words_on_screen());
    });
    app.apply_preferences();
}

/// Keeps the words the user has written, for the next dictation as well as the next start.
pub fn save_words(app: &App) {
    let text = ui::Settings::get(&app.window).get_words();
    if fs::read_to_string(paths::words_file()).unwrap_or_default() == text.as_str() {
        return;
    }
    *app.words.borrow_mut() = WordList::parse(&text);
    if let Err(e) = files::replace(&paths::words_file(), text.as_bytes()) {
        eprintln!("jirlee-lab: {e}");
    }
}
