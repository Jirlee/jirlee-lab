//! The small window that floats over the others while somebody dictates.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use jirlee_core::Language;
use jirlee_core::recognition::LiveText;
use jirlee_platform::Screen;
use slint::winit_030::winit::platform::x11::{EventLoopBuilderExtX11 as _, WindowAttributesExtX11 as _};
use slint::winit_030::{SlintEvent, winit::event_loop::EventLoop};
use slint::{BackendSelector, ComponentHandle as _, ModelRc, PhysicalPosition, PlatformError, Timer, VecModel};

use crate::app;
use crate::emblem;
use crate::ui::{self, Panel, Stage, Trouble};

/// The distance from the lower edge of the screen, which leaves room for a taskbar.
const ABOVE_EDGE: f32 = 48.0;

thread_local! {
    /// The window that is being made is the panel.
    static MAKING_PANEL: Cell<bool> = const { Cell::new(false) };
}

/// The panel and the clock that hides it.
pub struct FloatingPanel {
    panel: Panel,
    hide: Timer,
}

impl FloatingPanel {
    /// Chooses how windows are made. The window manager has no say about the panel: it can neither
    /// give it the cursor, which would take it away from where the text belongs, nor put it elsewhere.
    /// Only X11 knows such windows, so that is what is used on Wayland desktops as well.
    pub fn select_backend() -> Result<(), PlatformError> {
        let mut events = EventLoop::<SlintEvent>::with_user_event();
        events.with_x11();
        BackendSelector::new()
            .backend_name("winit".into())
            .renderer_name("software".into())
            .with_winit_event_loop_builder(events)
            .with_winit_window_attributes_hook(|attributes| if MAKING_PANEL.get() { attributes.with_override_redirect(true) } else { attributes })
            .select()
    }

    /// Makes the panel without showing it.
    pub fn new() -> Result<FloatingPanel, PlatformError> {
        MAKING_PANEL.set(true);
        let panel = Panel::new();
        MAKING_PANEL.set(false);
        Ok(FloatingPanel { panel: panel?, hide: Timer::default() })
    }

    /// The window, for its theme.
    pub fn window(&self) -> &Panel {
        &self.panel
    }

    pub fn connect(&self) {
        emblem::connect(&self.panel);
        self.panel.on_cancel(|| app::with(|app| app.dictation.cancel(app)));
        self.panel.on_finish(|| app::with(|app| app.dictation.finish(app)));
    }

    /// The model that the rings of sound follow.
    pub fn set_levels(&self, levels: &Rc<VecModel<f32>>) {
        self.panel.set_levels(ModelRc::from(Rc::clone(levels)));
    }

    /// What happens when the name of the language is pressed.
    pub fn on_other_language(&self, act: impl Fn() + 'static) {
        self.panel.on_other_language(act);
    }

    /// Shows that everything is now read in this language.
    pub fn speak(&self, language: Language) {
        // without any words there is nothing to read again
        if !(self.panel.get_settled().is_empty() && self.panel.get_open().is_empty()) {
            self.panel.set_stage(Stage::Preparing);
        }
        self.show_text(&LiveText::default());
        self.panel.set_language(ui::index(language));
    }

    /// Appears for a new dictation, with a way to change the language if there is another one.
    pub fn open(&self, language: Language, has_others: bool) {
        self.hide.stop();
        self.panel.set_stage(Stage::Preparing);
        self.panel.set_settled("".into());
        self.panel.set_open("".into());
        self.panel.set_clock("".into());
        self.panel.set_quiet(false);
        self.panel.set_language(ui::index(language));
        self.panel.set_has_others(has_others);
        self.panel.set_opaque(!jirlee_platform::has_compositor());
        self.appear();
    }

    /// Shows the panel on the screen the user is looking at.
    fn appear(&self) {
        if let Ok(screen) = Screen::under_pointer() {
            self.panel.window().set_position(self.place(screen));
        }
        if let Err(e) = self.panel.show() {
            eprintln!("jirlee-lab: {e}");
        }
    }

    /// In the middle at the bottom.
    fn place(&self, screen: Screen) -> PhysicalPosition {
        let window = self.panel.window();
        let (size, scale) = (window.size(), window.scale_factor());
        let below = size.height.cast_signed() + (ABOVE_EDGE * scale) as i32;
        PhysicalPosition::new(screen.x + (screen.width.cast_signed() - size.width.cast_signed()) / 2, screen.y + screen.height.cast_signed() - below)
    }

    pub fn show_text(&self, text: &LiveText) {
        self.panel.set_settled(text.settled.as_str().into());
        self.panel.set_open(text.open.as_str().into());
    }

    /// Hides the words of this dictation, or shows them.
    pub fn veil(&self, veiled: bool) {
        self.panel.set_veiled(veiled);
    }

    /// Swings the microphone with the voice.
    pub fn swing(&self, swing: f32) {
        self.panel.set_swing(swing);
    }

    pub fn show_clock(&self, clock: &str) {
        self.panel.set_clock(clock.into());
    }

    /// Shows that the microphone with this name is open.
    pub fn listen(&self, microphone: &str) {
        self.panel.set_microphone(microphone.into());
        self.panel.set_stage(Stage::Listening);
    }

    /// Shows that the microphone brings no sound.
    pub fn set_quiet(&self, quiet: bool) {
        self.panel.set_quiet(quiet);
    }

    pub fn show_stage(&self, stage: Stage) {
        self.panel.set_stage(stage);
    }

    /// Shows how it ended, and goes away.
    pub fn close(&self, stage: Stage) {
        self.panel.set_stage(stage);
        // it may be gone already when a paste turns out to have failed
        if !self.panel.window().is_visible() {
            self.appear();
        }
        let seconds = match stage {
            Stage::Done => 0.7,
            Stage::Nothing if self.panel.get_quiet() => 5.0,
            Stage::Copied | Stage::Nothing => 1.8,
            _ => 5.0,
        };
        self.hide.start(slint::TimerMode::SingleShot, Duration::from_secs_f32(seconds), || app::with(|app| app.panel.vanish()));
    }

    /// Shows why it did not work, and goes away.
    pub fn fail(&self, trouble: Trouble) {
        self.panel.set_trouble(trouble);
        self.close(Stage::Failed);
    }

    /// Goes away at once.
    pub fn vanish(&self) {
        self.hide.stop();
        if let Err(e) = self.panel.hide() {
            eprintln!("jirlee-lab: {e}");
        }
    }
}
