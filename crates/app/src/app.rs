//! Puts the app together: its windows, its pages and what runs behind them.
//!
//! Everything here lives on the interface's thread. Buttons and other threads reach it the same way,
//! through [`with`] and [`later`], so nothing needs a lock and no closure has to carry the app along.

use std::cell::{OnceCell, RefCell};
use std::error::Error;
use std::fs;
use std::rc::Rc;

use jirlee_core::models::ModelStore;
use jirlee_core::preferences::{self, Preferences};
use jirlee_core::text::WordList;
use jirlee_core::{Language, paths};
use jirlee_platform::instance::{Instance, Request};
use jirlee_platform::microphone::Watch;
use jirlee_platform::{APP_ID, Clipboard, when_asked_to_end};
use slint::winit_030::WinitWindowAccessor as _;
use slint::winit_030::winit::window::UserAttentionType;
use slint::{CloseRequestResponse, ComponentHandle as _, Global as _};

use crate::dictation::Dictation;
use crate::emblem;
use crate::pages::{
    correction::Correction,
    files::Files,
    history::History,
    languages::Languages,
    settings::{self, MicrophoneTrial},
};
use crate::panel::FloatingPanel;
use crate::privacy::Privacy;
use crate::toast::Toast;
use crate::ui::{self, Appearance, MainWindow, Page, Said, Theme, Tray};

/// The whole app.
pub struct App {
    pub window: MainWindow,
    pub panel: FloatingPanel,
    pub tray: Option<Tray>,
    pub store: ModelStore,
    pub preferences: RefCell<Preferences>,
    /// The user's own words, as written in the settings.
    pub words: RefCell<WordList>,
    pub dictation: Dictation,
    pub files: Files,
    pub history: History,
    pub correction: Correction,
    pub languages: Languages,
    pub trial: MicrophoneTrial,
    pub privacy: Privacy,
    pub toast: Toast,
    clipboard: RefCell<Option<Clipboard>>,
    /// Looks for the microphone, but only while somebody can see the result.
    watch: RefCell<Option<Watch>>,
}

thread_local! {
    static APP: OnceCell<Rc<App>> = const { OnceCell::new() };
}

/// Does something with the app, on the interface's thread. Before the app is there, nothing happens.
pub fn with(act: impl FnOnce(&App)) {
    if let Some(app) = APP.with(|app| app.get().cloned()) {
        act(&app);
    }
}

/// Does something with the app from any thread, soon.
pub fn later(act: impl FnOnce(&App) + Send + 'static) {
    // fails only while the app is ending
    let _ = slint::invoke_from_event_loop(move || with(act));
}

/// Runs the app until the user quits.
pub fn run(instance: &Instance, request: Request, hidden: bool) -> Result<(), Box<dyn Error>> {
    FloatingPanel::select_backend()?;
    slint::set_xdg_app_id(APP_ID)?;
    let is_new = !paths::preferences_file().exists();
    let preferences = Preferences::load(&paths::preferences_file());
    let words = fs::read_to_string(paths::words_file()).unwrap_or_default();
    let store = ModelStore::new(paths::models_dir());
    let app = Rc::new(App {
        window: MainWindow::new()?,
        panel: FloatingPanel::new()?,
        tray: Tray::new().inspect_err(|e| eprintln!("jirlee-lab: no icon next to the clock: {e}")).ok(),
        dictation: Dictation::new(&store, &preferences),
        files: Files::new(&store),
        history: History::new(),
        correction: Correction::default(),
        languages: Languages::default(),
        trial: MicrophoneTrial::default(),
        privacy: Privacy::default(),
        toast: Toast::default(),
        clipboard: RefCell::default(),
        watch: RefCell::default(),
        words: RefCell::new(WordList::parse(&words)),
        preferences: RefCell::new(preferences),
        store,
    });
    APP.with(|cell| cell.set(Rc::clone(&app))).map_err(|_| "the app is already running")?;
    app.connect(&words);
    app.window.set_welcoming(is_new);
    instance.serve(|request| later(move |app| app.answer(request)))?;
    if !hidden && request == Request::Show {
        app.show();
    }
    if request == Request::Toggle {
        later(|app| app.dictation.toggle(app));
    }
    when_asked_to_end(|| later(App::quit))?;
    slint::run_event_loop_until_quit()?;
    // it is only saved when the user pauses
    settings::save_words(&app);
    app.dictation.close(&app);
    Ok(())
}

impl App {
    fn connect(&self, words: &str) {
        self.window.window().on_close_requested(|| {
            // the app stays, or the talk key would do nothing
            with(|app| {
                *app.watch.borrow_mut() = None;
                app.trial.stop(app);
                ui::Privacy::get(&app.window).set_covered(false);
            });
            CloseRequestResponse::HideWindow
        });
        if let Some(tray) = &self.tray {
            tray.on_toggle(|| with(|app| app.dictation.toggle(app)));
            tray.on_open(|| with(App::show));
            tray.on_quit(|| with(App::quit));
        }
        emblem::connect(&self.window);
        self.window.on_welcomed(|language| with(|app| settings::choose_language(app, language)));
        self.panel.connect();
        self.dictation.connect(self);
        self.files.connect(self);
        self.history.connect(self);
        self.correction.connect(self);
        self.languages.connect(self);
        self.privacy.connect(self);
        Toast::connect(self);
        settings::connect(self, words);
        self.apply_preferences();
    }

    /// Brings the window to the front.
    pub fn show(&self) {
        if let Err(e) = self.window.show() {
            eprintln!("jirlee-lab: {e}");
        }
        self.window.window().with_winit_window(|window| {
            window.set_minimized(false);
            window.focus_window();
            window.request_user_attention(Some(UserAttentionType::Informational));
        });
        let mut watch = self.watch.borrow_mut();
        if watch.is_none() {
            *watch = Some(Watch::start(|found| later(move |app| app.dictation.show_microphone(app, &found))));
        }
        self.privacy.guard(self);
        self.history.ask_once(self);
    }

    /// Opens a page, in front of everything else.
    pub fn show_page(&self, page: Page) {
        self.window.set_page(page);
        self.show();
    }

    /// Whether the user is typing into this window.
    pub fn is_in_front(&self) -> bool {
        self.window.window().with_winit_window(|window| window.has_focus()).unwrap_or(false)
    }

    fn answer(&self, request: Request) {
        match request {
            Request::Show => self.show(),
            Request::Toggle => self.dictation.toggle(self),
            Request::Cancel => self.dictation.cancel(self),
        }
    }

    /// Ends the app.
    pub fn quit(&self) {
        // the rest may take a moment
        let _ = self.window.hide();
        // fails only when it is ending already
        let _ = slint::quit_event_loop();
    }

    /// The language of the interface.
    pub fn language(&self) -> Language {
        self.preferences.borrow().interface
    }

    /// Changes a preference and keeps it.
    pub fn prefer(&self, change: impl FnOnce(&mut Preferences)) {
        change(&mut self.preferences.borrow_mut());
        if let Err(e) = self.preferences.borrow().save(&paths::preferences_file()) {
            eprintln!("jirlee-lab: {e}");
        }
    }

    /// Makes the interface look and speak as the user prefers.
    pub fn apply_preferences(&self) {
        let preferences = self.preferences.borrow().clone();
        let code = match preferences.interface {
            Language::English => "",
            other => other.code(),
        };
        if let Err(e) = slint::select_bundled_translation(code) {
            eprintln!("jirlee-lab: {e}");
        }
        let rtl = preferences.interface == Language::Sorani;
        let appearance = match preferences.appearance {
            preferences::Appearance::System => Appearance::System,
            preferences::Appearance::Light => Appearance::Light,
            preferences::Appearance::Dark => Appearance::Dark,
        };
        // each window has a theme of its own
        for theme in [Theme::get(&self.window), Theme::get(self.panel.window())] {
            theme.set_rtl(rtl);
            theme.set_appearance(appearance);
        }
        self.privacy.apply(self);
        self.dictation.apply(self);
        self.languages.refresh(self);
        self.files.refresh(self);
        self.history.refresh(self);
    }

    /// Uses the clipboard, which is opened when it is needed for the first time.
    pub fn clipboard(&self, act: impl FnOnce(&mut Clipboard) -> jirlee_platform::Result<()>) -> jirlee_platform::Result<()> {
        let mut clipboard = self.clipboard.borrow_mut();
        let open = match clipboard.take() {
            Some(open) => open,
            None => Clipboard::new()?,
        };
        act(clipboard.insert(open))
    }

    /// Takes back the text that waits in the clipboard, if it is one of ours.
    pub fn forget_clipboard(&self) {
        if let Some(Err(e)) = self.clipboard.borrow_mut().as_mut().map(Clipboard::forget) {
            eprintln!("jirlee-lab: {e}");
        }
    }

    /// Copies a text for the user to paste.
    pub fn copy(&self, text: &str) {
        let copied = self.clipboard(|c| c.copy(text)).inspect_err(|e| eprintln!("jirlee-lab: {e}")).is_ok();
        self.toast.say(self, if copied { Said::Copied } else { Said::NotCopied });
    }

    /// Whether this language can be written now.
    pub fn is_ready(&self, language: i32) -> bool {
        self.store.is_ready(ui::language(language))
    }
}
