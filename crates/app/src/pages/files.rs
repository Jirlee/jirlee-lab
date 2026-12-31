//! The page that writes down recordings.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use jirlee_core::Error;
use jirlee_core::media::{Format, Style};
use jirlee_core::models::ModelStore;
use jirlee_core::recognition::{LanguageChoice, Settings};
use slint::winit_030::winit::event::WindowEvent;
use slint::winit_030::{EventResult, WinitWindowAccessor as _};
use slint::{ComponentHandle as _, Global as _, Model as _, ModelRc, VecModel};

use crate::app::{self, App};
use crate::ui::{self, FileStage, Page};
use crate::work::files::{Job, Recordings, Report};

/// The formats in the order of the page.
const FORMATS: [Format; 6] = [Format::Txt, Format::Pdf, Format::Srt, Format::Vtt, Format::Lrc, Format::Json];
const STYLES: [Style; 3] = [Style::Line, Style::ShortLine, Style::Word];

/// The recordings on the page, and the thread that reads them.
pub struct Files {
    worker: Recordings,
    /// In the order of the page.
    recordings: RefCell<Vec<Recording>>,
    rows: Rc<VecModel<ui::Recording>>,
    formats: Rc<VecModel<bool>>,
    next: Cell<u64>,
}

struct Recording {
    id: u64,
    path: PathBuf,
    text: String,
}

impl Files {
    pub fn new(store: &ModelStore) -> Files {
        Files {
            worker: Recordings::new(store.clone(), |id, report| app::later(move |app| app.files.report(app, id, report))),
            recordings: RefCell::default(),
            rows: Rc::default(),
            formats: Rc::new(VecModel::from(vec![true, false, true, false, false, false])),
            next: Cell::default(),
        }
    }

    /// Expects this language in the recordings, until another one is chosen for them.
    pub fn speak(&self, app: &App, language: i32) {
        ui::Files::get(&app.window).set_speech(language);
        self.refresh(app);
    }

    pub fn connect(&self, app: &App) {
        let page = ui::Files::get(&app.window);
        page.set_recordings(ModelRc::from(Rc::clone(&self.rows)));
        page.set_formats(ModelRc::from(Rc::clone(&self.formats)));
        page.set_speech(ui::index(app.preferences.borrow().speech));
        page.on_get_model(|| {
            app::with(|app| app.languages.get(app, ui::language(ui::Files::get(&app.window).get_speech())));
        });
        page.on_set_speech(|_| app::with(|app| app.files.refresh(app)));
        page.on_choose(|| app::with(choose));
        page.on_copy(|index| app::with(|app| app.files.at(index, |r| app.copy(&r.text))));
        page.on_show(|index| app::with(|app| app.files.at(index, |r| show_folder(&r.path))));
        page.on_remove(|index| app::with(|app| app.files.remove(index)));
        page.on_set_format(|index, on| {
            app::with(|app| {
                let formats = &app.files.formats;
                formats.set_row_data(index.cast_unsigned() as usize, on);
                // without any, nobody would find the result
                if formats.iter().all(|on| !on) {
                    formats.set_row_data(0, true);
                }
            });
        });
        app.window.window().on_winit_window_event(|_, event| {
            match event {
                WindowEvent::DroppedFile(path) => app::with(|app| {
                    ui::Files::get(&app.window).set_dragging(false);
                    app.files.add(app, path);
                }),
                WindowEvent::HoveredFile(_) => app::with(|app| {
                    app.window.set_page(Page::Files);
                    ui::Files::get(&app.window).set_dragging(true);
                }),
                WindowEvent::HoveredFileCancelled => app::with(|app| ui::Files::get(&app.window).set_dragging(false)),
                _ => {}
            }
            EventResult::Propagate
        });
    }

    /// Follows the installed models.
    #[expect(clippy::unused_self, reason = "like the other pages")]
    pub fn refresh(&self, app: &App) {
        let page = ui::Files::get(&app.window);
        page.set_ready(app.is_ready(page.get_speech()));
    }

    fn at(&self, index: i32, act: impl FnOnce(&Recording)) {
        if let Some(recording) = self.recordings.borrow().get(index.cast_unsigned() as usize) {
            act(recording);
        }
    }

    fn add(&self, app: &App, path: &Path) {
        let page = ui::Files::get(&app.window);
        let id = self.next.replace(self.next.get() + 1);
        let settings = Settings { language: LanguageChoice::Fixed(ui::language(page.get_speech())), words: app.words.borrow().clone() };
        let formats = FORMATS.into_iter().zip(self.formats.iter()).filter_map(|(format, on)| on.then_some(format)).collect();
        let style = STYLES[page.get_style().clamp(0, 2).cast_unsigned() as usize];
        self.recordings.borrow_mut().push(Recording { id, path: path.to_path_buf(), text: String::new() });
        self.rows.push(ui::Recording { name: file_name(path).into(), ..ui::Recording::default() });
        self.worker.add(Job { id, path: path.to_path_buf(), settings, formats, style });
    }

    fn remove(&self, index: i32) {
        let index = index.cast_unsigned() as usize;
        if index < self.recordings.borrow().len() {
            let recording = self.recordings.borrow_mut().remove(index);
            self.worker.stop(recording.id);
            self.rows.remove(index);
        }
    }

    /// Takes away the recordings that have been written down. The files next to them belong to the user.
    pub fn forget(&self) {
        for index in (0..self.rows.row_count()).rev() {
            if self.rows.row_data(index).is_some_and(|row| row.copyable) {
                self.remove(index as i32);
            }
        }
    }

    fn report(&self, app: &App, id: u64, report: Report) {
        let mut recordings = self.recordings.borrow_mut();
        let Some(index) = recordings.iter().position(|r| r.id == id) else { return };
        let Some(mut row) = self.rows.row_data(index) else { return };
        row.detail = String::new().into();
        row.stage = match report {
            Report::Reading => FileStage::Reading,
            Report::Done(done) => {
                row.done = done;
                row.percent = ui::percent(done, app.language()).into();
                FileStage::Working
            }
            Report::Finished(text, files) => {
                recordings[index].text = text;
                row.copyable = true;
                match files {
                    Ok(files) => {
                        row.detail = files.iter().map(|f| file_name(f)).collect::<Vec<_>>().join("   ").into();
                        FileStage::Done
                    }
                    Err(e) => {
                        row.detail = e.to_string().into();
                        FileStage::Failed
                    }
                }
            }
            Report::Failed(Error::NoSpeech(_)) => FileStage::Silent,
            Report::Failed(Error::FfmpegMissing(_)) => FileStage::NeedsFfmpeg,
            Report::Failed(Error::UnreadableAudio(_)) => FileStage::Unreadable,
            Report::Failed(e) => {
                row.detail = e.to_string().into();
                FileStage::Failed
            }
        };
        self.rows.set_row_data(index, row);
    }
}

fn choose(app: &App) {
    let page = ui::Files::get(&app.window);
    page.set_no_dialog(false);
    let (title, kind) = (page.get_dialog_title(), page.get_dialog_kind());
    std::thread::spawn(move || match jirlee_platform::files::choose_recordings(&title, &kind) {
        Ok(files) => app::later(move |app| files.iter().for_each(|file| app.files.add(app, file))),
        Err(e) => {
            eprintln!("jirlee-lab: {e}");
            app::later(|app| ui::Files::get(&app.window).set_no_dialog(true));
        }
    });
}

fn show_folder(recording: &Path) {
    if let Err(e) = jirlee_platform::files::open(recording.parent().unwrap_or(Path::new("."))) {
        eprintln!("jirlee-lab: {e}");
    }
}

fn file_name(path: &Path) -> String {
    path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned()
}
