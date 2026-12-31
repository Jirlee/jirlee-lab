//! The page where models are downloaded and removed.

use std::cell::{Cell, RefCell};

use jirlee_core::models::ModelFile;
use jirlee_core::{Error, Language};
use slint::{Global as _, ModelRc};

use crate::app::{self, App};
use crate::ui::{self, ModelStage, Page};
use crate::work::downloads::{Download, Report};

const MEGABYTE: f64 = 1_000_000.0;

/// The download that is going on, if any, and what became of the last one.
#[derive(Default)]
pub struct Languages {
    download: RefCell<Option<(Download, Report)>>,
    next: Cell<u64>,
}

impl Languages {
    pub fn connect(&self, app: &App) {
        let page = ui::Languages::get(&app.window);
        page.on_download(|index| app::with(|app| app.languages.start(app, ui::language(index))));
        page.on_stop(|| app::with(|app| app.languages.stop(app)));
        page.on_remove(|index| app::with(|app| app.languages.remove(app, ui::language(index))));
    }

    /// Downloads the model that another page has asked for, and shows how far it is.
    pub fn get(&self, app: &App, language: Language) {
        app.window.set_page(Page::Languages);
        self.start(app, language);
    }

    /// Downloads a model.
    pub fn start(&self, app: &App, language: Language) {
        self.stop(app);
        let report = |id, report| app::later(move |app| app.languages.report(app, id, report));
        let id = self.next.replace(self.next.get() + 1);
        let download = Download::start(app.store.clone(), id, language, report);
        *self.download.borrow_mut() = Some((download, Report::Received(0, 1)));
        self.refresh(app);
    }

    /// Stops the download. What has arrived is kept.
    pub fn stop(&self, app: &App) {
        if let Some((download, _)) = self.download.borrow_mut().take() {
            download.stop();
        }
        self.refresh(app);
    }

    fn report(&self, app: &App, id: u64, report: Report) {
        let mut download = self.download.borrow_mut();
        let Some((_, last)) = download.as_mut().filter(|(d, _)| d.id == id) else { return };
        let ended = matches!(report, Report::Ended(_));
        *last = report;
        if matches!(last, Report::Ended(Ok(()))) {
            *download = None;
        }
        drop(download);
        self.refresh(app);
        if ended {
            // other pages wait for the model
            app.dictation.apply(app);
            app.files.refresh(app);
        }
    }

    fn remove(&self, app: &App, language: Language) {
        if let Err(e) = app.store.remove(ModelFile::of(language)) {
            eprintln!("jirlee-lab: {e}");
        }
        app.apply_preferences();
    }

    /// Shows what is installed.
    pub fn refresh(&self, app: &App) {
        let models: Vec<ui::Model> = Language::ALL.into_iter().map(|language| self.model(app, language)).collect();
        ui::Languages::get(&app.window).set_models(ModelRc::from(models.as_slice()));
        ui::Dictation::get(&app.window).set_model(self.model(app, app.preferences.borrow().speech));
    }

    fn model(&self, app: &App, language: Language) -> ui::Model {
        let interface = app.language();
        let missing: u64 = ModelFile::needed_for(language).into_iter().filter(|f| !app.store.has(*f)).map(|f| f.download_size).sum();
        let megabytes = |bytes: u64| interface.number(format!("{:.0}", bytes as f64 / MEGABYTE));
        let mut model = ui::Model { size: megabytes(missing).into(), ..ui::Model::default() };
        let download = self.download.borrow();
        // one file writes both kinds of Kurdish, so it is on its way for both
        let last = download.as_ref().filter(|(d, _)| ModelFile::of(d.language) == ModelFile::of(language)).map(|(_, last)| last);
        model.stage = match last {
            Some(Report::Received(bytes, all)) => {
                model.done = (*bytes as f64 / *all as f64) as f32;
                model.percent = ui::percent(model.done, interface).into();
                ModelStage::Loading
            }
            Some(Report::Waiting) => ModelStage::Waiting,
            Some(Report::Ended(Err(Error::ChecksumMismatch(_)))) => ModelStage::Damaged,
            Some(Report::Ended(Err(Error::Download { .. }))) => ModelStage::Offline,
            Some(Report::Ended(Err(e))) => {
                model.detail = e.to_string().into();
                ModelStage::Failed
            }
            _ if missing == 0 => ModelStage::Installed,
            _ => ModelStage::Absent,
        };
        model
    }
}
