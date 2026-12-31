//! Fetches the model of a language.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::thread;
use std::time::{Duration, Instant};

use jirlee_core::models::{Downloader, ModelFile, ModelStore, Progress};
use jirlee_core::{Error, Language, Result};

/// How a download is getting on.
#[derive(Debug)]
pub enum Report {
    /// Bytes that are here, of all that this language needs.
    Received(u64, u64),
    /// The connection is gone; it goes on by itself.
    Waiting,
    /// It ended.
    Ended(Result<()>),
}

/// A download that is going on.
#[derive(Debug)]
pub struct Download {
    /// Its number, which comes with every report about it.
    pub id: u64,
    /// The language whose files are fetched.
    pub language: Language,
    stop: Arc<AtomicBool>,
}

impl Download {
    /// Begins to fetch. `report` is called on another thread.
    pub fn start(store: ModelStore, id: u64, language: Language, report: impl Fn(u64, Report) + Send + 'static) -> Download {
        let stop = Arc::<AtomicBool>::default();
        let download = Download { id, language, stop: Arc::clone(&stop) };
        let report = move |r| report(id, r);
        thread::spawn(move || {
            let files = ModelFile::needed_for(language).into_iter().filter(|f| !store.has(*f)).collect::<Vec<_>>();
            let all = files.iter().map(|f| f.download_size).sum();
            // a picture that changes more often than this only costs time
            let mut shown = Instant::now().checked_sub(Duration::from_secs(1));
            let result = Downloader::new(&store).fetch(language, &stop, &mut |progress| match progress {
                Progress::Waiting { .. } => report(Report::Waiting),
                Progress::Received { file, bytes } => {
                    if shown.is_none_or(|t| t.elapsed() > Duration::from_millis(100)) {
                        shown = Some(Instant::now());
                        let before: u64 = files.iter().take_while(|f| **f != file).map(|f| f.download_size).sum();
                        report(Report::Received(before + bytes, all));
                    }
                }
            });
            if !matches!(result, Err(Error::Cancelled)) {
                report(Report::Ended(result));
            }
        });
        download
    }

    /// Stops it, and what has arrived is kept. A report may still be on its way.
    pub fn stop(&self) {
        self.stop.store(true, Relaxed);
    }
}
