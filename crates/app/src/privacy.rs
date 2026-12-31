//! Keeps what was said from other eyes: out of screenshots, and off the disk when the user wants that.

use std::cell::Cell;
use std::time::Duration;

use jirlee_core::preferences::WordsOnScreen;
use jirlee_platform::screenshots;
use slint::winit_030::WinitWindowAccessor as _;
use slint::{ComponentHandle as _, Global as _, Timer, TimerMode, Window};

use crate::app::{self, App};
use crate::ui;

/// How long the windows are gone after the Print key: enough to paint them without the words.
const BLINK: Duration = Duration::from_millis(400);

/// Whether words may be seen right now.
#[derive(Default)]
pub struct Privacy {
    blink: Timer,
    /// A program that takes screenshots has a window open.
    is_watched: Cell<bool>,
}

impl Privacy {
    #[expect(clippy::unused_self, reason = "like the other parts")]
    pub fn connect(&self, app: &App) {
        let page = ui::Privacy::get(&app.window);
        page.on_uncover(|| app::with(|app| ui::Privacy::get(&app.window).set_covered(false)));
        page.on_erase(|| app::with(erase));
        let watch = screenshots::watch(|open| {
            app::later(move |app| {
                app.privacy.is_watched.set(open);
                if open {
                    app.privacy.cover(app);
                }
            });
        });
        if let Err(e) = watch {
            eprintln!("jirlee-lab: programs for screenshots are not noticed: {e}");
        }
    }

    /// Follows the preferences.
    pub fn apply(&self, app: &App) {
        let wanted = app.preferences.borrow().words_on_screen;
        let page = ui::Privacy::get(&app.window);
        page.set_careful(wanted == WordsOnScreen::Never);
        if wanted == WordsOnScreen::Always {
            page.set_covered(false);
        }
        self.guard(app);
    }

    /// Gets the windows ready to disappear at the Print key. To be called whenever one has been shown.
    #[expect(clippy::unused_self, reason = "like the other parts")]
    pub fn guard(&self, app: &App) {
        let windows = if app.preferences.borrow().words_on_screen == WordsOnScreen::Always {
            Vec::new()
        } else {
            [app.window.window(), app.panel.window().window()].into_iter().filter_map(number).collect()
        };
        app.dictation.with_keyboard(|keyboard| keyboard.hang_curtains(&windows));
    }

    /// The Print key went down, and the windows are gone already. They come back without the words.
    pub fn print_key(&self, app: &App) {
        self.cover(app);
        self.blink.start(TimerMode::SingleShot, BLINK, || app::with(come_back));
    }

    /// Covers every word at once, because a screenshot is about to be taken. They stay covered until the user
    /// clicks on them: nobody tells when the picture is done.
    #[expect(clippy::unused_self, reason = "like the other parts")]
    pub fn cover(&self, app: &App) {
        if app.preferences.borrow().words_on_screen == WordsOnScreen::Always {
            return;
        }
        app.panel.veil(true);
        if app.window.window().is_visible() {
            ui::Privacy::get(&app.window).set_covered(true);
        }
    }

    /// Whether the next dictation has to hide its words.
    pub fn hides_words(&self, app: &App) -> bool {
        match app.preferences.borrow().words_on_screen {
            WordsOnScreen::Always => false,
            WordsOnScreen::UntilScreenshot => self.is_watched.get(),
            WordsOnScreen::Never => true,
        }
    }
}

/// Shows the windows again and paints all of them, because the X server has kept nothing.
fn come_back(app: &App) {
    app.dictation.with_keyboard(jirlee_platform::Keyboard::open_curtains);
    for page in [ui::Privacy::get(&app.window), ui::Privacy::get(app.panel.window())] {
        page.set_back(!page.get_back());
    }
}

/// The number of a window on X11, if it exists yet.
fn number(window: &Window) -> Option<u32> {
    window.with_winit_window(|window| u64::from(window.id())).and_then(|number| number.try_into().ok())
}

/// Deletes everything that was said, from the disk and from this window. There is no way back.
fn erase(app: &App) {
    app.dictation.forget(app);
    app.files.forget();
    app.correction.forget(app);
    app.forget_clipboard();
    app.history.erase(app);
}
