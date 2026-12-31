//! Lets the user see whether the microphone hears them. Nothing is recognised or kept.

use std::sync::Arc;
use std::sync::mpsc::{self, Sender};
use std::thread;
use std::time::Duration;

use jirlee_platform::Microphone;

use super::dictation::loudness;

/// A forgotten trial ends by itself after this time.
const LENGTH: Duration = Duration::from_secs(12);

/// A microphone that is being tried. It stops when this is dropped.
#[derive(Debug)]
pub struct Trial {
    /// Its number, which comes with every report about it.
    pub id: u64,
    // the thread ends when this is gone
    _alive: Sender<()>,
}

impl Trial {
    /// Begins to listen. `report` is told on other threads how loud it is, from 0 to 1, and `None` at the end.
    pub fn start(id: u64, report: impl Fn(u64, Option<f32>) + Send + Sync + 'static) -> Trial {
        let (alive, end) = mpsc::channel();
        let report = Arc::new(report);
        thread::spawn(move || {
            let meter = Arc::clone(&report);
            match Microphone::open(move |samples| meter(id, Some(loudness(&samples)))) {
                Ok(_microphone) => {
                    let _ = end.recv_timeout(LENGTH);
                }
                // the page says already what is wrong with the microphone
                Err(e) => eprintln!("jirlee-lab: {e}"),
            }
            report(id, None);
        });
        Trial { id, _alive: alive }
    }
}
