//! The short messages at the bottom of the window, and the way back from what they tell.

use std::cell::RefCell;
use std::time::Duration;

use slint::{Global as _, Timer, TimerMode};

use crate::app::{self, App};
use crate::ui::{self, Said};

/// How long a message stays.
const SHORT: Duration = Duration::from_millis(2200);
/// How long it stays when it offers a way back.
const LONG: Duration = Duration::from_secs(8);

type Undo = Box<dyn FnOnce(&App)>;

/// The message that is shown.
#[derive(Default)]
pub struct Toast {
    undo: RefCell<Option<Undo>>,
    hide: Timer,
}

impl Toast {
    pub fn connect(app: &App) {
        ui::Toast::get(&app.window).on_undo(|| {
            app::with(|app| {
                let undo = app.toast.undo.take();
                app.toast.leave(app);
                if let Some(undo) = undo {
                    undo(app);
                }
            });
        });
    }

    /// Tells what has happened.
    pub fn say(&self, app: &App, said: Said) {
        self.show(app, said, None);
    }

    /// Tells what has happened and offers to take it back.
    pub fn offer(&self, app: &App, said: Said, undo: impl FnOnce(&App) + 'static) {
        self.show(app, said, Some(Box::new(undo)));
    }

    fn show(&self, app: &App, said: Said, undo: Option<Undo>) {
        let page = ui::Toast::get(&app.window);
        page.set_undoable(undo.is_some());
        page.set_said(said);
        self.hide.start(TimerMode::SingleShot, if undo.is_some() { LONG } else { SHORT }, || app::with(|app| app.toast.leave(app)));
        *self.undo.borrow_mut() = undo;
    }

    /// What was offered is gone with the message.
    fn leave(&self, app: &App) {
        self.hide.stop();
        *self.undo.borrow_mut() = None;
        ui::Toast::get(&app.window).set_said(Said::Nothing);
    }
}
