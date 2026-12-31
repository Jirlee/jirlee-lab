//! Writes down recordings, one after the other.

use std::collections::HashSet;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use jirlee_core::media::{self, Format, Style};
use jirlee_core::models::ModelStore;
use jirlee_core::recognition::{Recognizer, Settings, join};
use jirlee_core::{Error, Result};

/// The model leaves the memory when no recording has come for this long.
const IDLE: Duration = Duration::from_secs(30);

/// A recording to write down.
#[derive(Debug)]
pub struct Job {
    /// Its number, which comes with every report about it.
    pub id: u64,
    /// The recording.
    pub path: PathBuf,
    /// Its language and the user's words.
    pub settings: Settings,
    /// The files to write.
    pub formats: Vec<Format>,
    /// How much a subtitle shows at a time.
    pub style: Style,
}

/// How a recording is getting on.
#[derive(Debug)]
pub enum Report {
    /// The sound is being read from the file.
    Reading,
    /// How much is written down, from 0 to 1.
    Done(f32),
    /// All of it: the text, and the files that were written if that was possible.
    Finished(String, Result<Vec<PathBuf>>),
    /// It did not work.
    Failed(Error),
}

/// The thread that recordings are read on.
#[derive(Debug)]
pub struct Recordings {
    jobs: Sender<Job>,
    unwanted: Arc<Mutex<HashSet<u64>>>,
}

impl Recordings {
    /// `report` is called on that thread.
    pub fn new(store: ModelStore, report: impl Fn(u64, Report) + Send + 'static) -> Recordings {
        let (jobs, queue) = mpsc::channel();
        let unwanted = Arc::<Mutex<HashSet<u64>>>::default();
        let recordings = Recordings { jobs, unwanted: Arc::clone(&unwanted) };
        thread::spawn(move || work(&store, &queue, &unwanted, &report));
        recordings
    }

    /// Puts a recording at the end of the queue.
    pub fn add(&self, job: Job) {
        // the thread lives as long as the app
        let _ = self.jobs.send(job);
    }

    /// Stops a recording, or keeps it from being started. No more reports follow.
    pub fn stop(&self, id: u64) {
        self.unwanted.lock().unwrap_or_else(PoisonError::into_inner).insert(id);
    }
}

fn work(store: &ModelStore, queue: &Receiver<Job>, unwanted: &Mutex<HashSet<u64>>, report: &impl Fn(u64, Report)) {
    let mut ready: Option<(Settings, Recognizer)> = None;
    loop {
        let job = match queue.recv_timeout(if ready.is_some() { IDLE } else { Duration::MAX }) {
            Ok(job) => job,
            Err(RecvTimeoutError::Timeout) => {
                ready = None;
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => return,
        };
        let is_unwanted = || unwanted.lock().unwrap_or_else(PoisonError::into_inner).contains(&job.id);
        let tell = |r: Report| {
            if !is_unwanted() {
                report(job.id, r);
            }
        };
        if is_unwanted() {
            continue;
        }
        tell(Report::Reading);
        let result = one(store, &job, &mut ready, &mut |done| {
            tell(Report::Done(done));
            if is_unwanted() { ControlFlow::Break(()) } else { ControlFlow::Continue(()) }
        });
        tell(result.map_or_else(Report::Failed, |(text, files)| Report::Finished(text, files)));
    }
}

fn one(
    store: &ModelStore,
    job: &Job,
    ready: &mut Option<(Settings, Recognizer)>,
    step: &mut dyn FnMut(f32) -> ControlFlow<()>,
) -> Result<(String, Result<Vec<PathBuf>>)> {
    let audio = media::load(&job.path)?;
    if ready.as_ref().is_none_or(|(loaded, _)| *loaded != job.settings) {
        // two models at once would take twice the memory
        *ready = None;
        *ready = Some((job.settings.clone(), Recognizer::new(store, job.settings.clone())?));
    }
    let Some((_, recognizer)) = ready else { return Err(Error::NoModels) };
    let transcript = recognizer.transcribe(&audio, step)?;
    if transcript.words.is_empty() {
        return Err(Error::NoSpeech(job.path.clone()));
    }
    let folder = job.path.parent().unwrap_or(Path::new(""));
    Ok((join(&transcript.words), media::export(&job.path, folder, &transcript, job.style, &job.formats)))
}
