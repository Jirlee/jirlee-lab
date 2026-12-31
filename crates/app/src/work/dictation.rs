//! Listens to the microphone and writes down what it hears.

use std::mem;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use jirlee_core::models::ModelStore;
use jirlee_core::recognition::{LanguageChoice, LiveText, Recognizer, Settings, join};
use jirlee_core::text::WordList;
use jirlee_core::{Language, SAMPLE_RATE};
use jirlee_platform::{Hush, Microphone};

/// The model leaves the memory when nobody has spoken for this long.
const IDLE: Duration = Duration::from_secs(300);
/// The last word is often still on its way when the key is let go.
const TAIL: Duration = Duration::from_millis(150);
/// A microphone that brings nothing for this long has been unplugged.
const DEAF: Duration = Duration::from_secs(3);

/// What happens during a dictation, in this order.
#[derive(Debug)]
pub enum Report {
    /// The microphone with this name is open: speak.
    Listening(String),
    /// How loud it is, from 0 to 1, and for how long it has been listening.
    Level(f32, Duration),
    /// The text so far, in the language it is read in.
    Text(Language, LiveText),
    /// The final text and its language. Empty when nothing was said.
    Finished(Language, String),
    /// It did not work.
    Failed(Failure),
}

/// Why a dictation did not work.
#[derive(Debug)]
pub enum Failure {
    /// Something about the microphone.
    Microphone(jirlee_platform::Error),
    /// Something about the model.
    Recognizer(jirlee_core::Error),
}

/// What goes from the microphone and the user to the thread that writes.
#[derive(Debug, PartialEq)]
enum Sound {
    Heard(Vec<f32>),
    /// Everything is meant to be in this language, also what has been said already.
    Speak(Language),
    Finish,
}

/// Something to listen to.
struct Job {
    id: u64,
    language: Language,
    words: WordList,
    hush: bool,
    sender: Sender<Sound>,
    sound: Receiver<Sound>,
    cancelled: Arc<AtomicBool>,
}

/// Something to write down, beginning while it is still being said.
struct Speech {
    id: u64,
    language: Language,
    words: WordList,
    sound: Receiver<Sound>,
    cancelled: Arc<AtomicBool>,
}

/// A dictation that is going on.
#[derive(Debug)]
pub struct Running {
    /// Its number, which comes with every report about it.
    pub id: u64,
    sender: Sender<Sound>,
    cancelled: Arc<AtomicBool>,
}

impl Running {
    /// Stops listening. The text follows.
    pub fn finish(&self) {
        // fails when it has ended by itself
        let _ = self.sender.send(Sound::Finish);
    }

    /// Goes on in another language and reads again what has been said so far.
    pub fn speak(&self, language: Language) {
        let _ = self.sender.send(Sound::Speak(language));
    }

    /// Stops listening. No more reports follow.
    pub fn cancel(&self) {
        self.cancelled.store(true, Relaxed);
        self.finish();
    }
}

/// The two threads that dictations run on. One listens and one writes, so the next dictation can begin while
/// the last words of this one are still being written.
#[derive(Debug)]
pub struct Dictations {
    /// Gone when the app is ending.
    jobs: Option<Sender<Job>>,
    threads: Vec<JoinHandle<()>>,
    next: u64,
}

impl Dictations {
    /// `report` is called on those threads.
    pub fn new(store: ModelStore, report: impl Fn(u64, Report) + Send + Sync + 'static) -> Dictations {
        let report = Arc::new(report);
        let (jobs, to_hear) = mpsc::channel();
        let (speeches, to_write) = mpsc::channel();
        let ear = Arc::clone(&report);
        let threads = vec![thread::spawn(move || listen(&to_hear, &speeches, &ear)), thread::spawn(move || write(&store, &to_write, &*report))];
        Dictations { jobs: Some(jobs), threads, next: 0 }
    }

    /// Begins to listen, with `hush` while nothing else can be heard.
    pub fn start(&mut self, language: Language, words: WordList, hush: bool) -> Running {
        let (sender, sound) = mpsc::channel();
        let running = Running { id: self.next, sender: sender.clone(), cancelled: Arc::default() };
        self.next += 1;
        let job = Job { id: running.id, language, words, hush, sender, sound, cancelled: Arc::clone(&running.cancelled) };
        if let Some(jobs) = &self.jobs {
            // the thread waits for jobs as long as this exists
            let _ = jobs.send(job);
        }
        running
    }

    /// Waits until the microphone and the loudspeaker are as they were. Cancel what is going on first.
    pub fn end(&mut self) {
        self.jobs = None;
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
    }
}

/// Keeps up with the microphone, however far behind the writing is.
fn listen<R: Fn(u64, Report) + Send + Sync + 'static>(jobs: &Receiver<Job>, speeches: &Sender<Speech>, report: &Arc<R>) {
    if let Err(e) = Hush::recover() {
        eprintln!("jirlee-lab: {e}");
    }
    for Job { id, language, words, hush, sender, sound, cancelled } in jobs {
        let (meter, meter_cancelled) = (Arc::clone(report), Arc::clone(&cancelled));
        let mut heard = 0;
        let microphone = Microphone::open(move |samples| {
            heard += samples.len();
            if !meter_cancelled.load(Relaxed) {
                meter(id, Report::Level(loudness(&samples), Duration::from_secs_f64(heard as f64 / SAMPLE_RATE as f64)));
            }
            let _ = sender.send(Sound::Heard(samples));
        });
        let microphone = match microphone {
            Ok(open) => open,
            Err(e) => {
                report(id, Report::Failed(Failure::Microphone(e)));
                continue;
            }
        };
        let _hush = hush.then(Hush::start).and_then(|hush| {
            hush.unwrap_or_else(|e| {
                eprintln!("jirlee-lab: {e}");
                None
            })
        });
        report(id, Report::Listening(microphone.name().to_owned()));
        let (parts, to_write) = mpsc::channel();
        let _ = speeches.send(Speech { id, language, words, sound: to_write, cancelled: Arc::clone(&cancelled) });
        // sending fails when the writing has failed
        let _ = until_finished(&sound, &cancelled).try_for_each(|part| parts.send(part));
    }
}

/// Writes down one speech after the other.
fn write(store: &ModelStore, speeches: &Receiver<Speech>, report: &impl Fn(u64, Report)) {
    let mut ready = None;
    loop {
        match speeches.recv_timeout(if ready.is_some() { IDLE } else { Duration::MAX }) {
            Ok(speech) => {
                let (id, cancelled) = (speech.id, Arc::clone(&speech.cancelled));
                let tell = |r| {
                    if !cancelled.load(Relaxed) {
                        report(id, r);
                    }
                };
                let result = transcribe(store, speech, &mut ready, |language, text| tell(Report::Text(language, text)));
                tell(result.map_or_else(|e| Report::Failed(Failure::Recognizer(e)), |(language, text)| Report::Finished(language, text)));
            }
            Err(RecvTimeoutError::Timeout) => ready = None,
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// Gives the text and its language. Keeps the recognizer in `ready` for the next time.
fn transcribe(
    store: &ModelStore,
    speech: Speech,
    ready: &mut Option<Recognizer>,
    tell: impl Fn(Language, LiveText),
) -> jirlee_core::Result<(Language, String)> {
    let Speech { mut language, words, sound, cancelled, .. } = speech;
    // everything that has been said, in case it has to be read in another language
    let mut said: Vec<f32> = Vec::new();
    loop {
        let settings = Settings { language: LanguageChoice::Fixed(language), words: words.clone() };
        let recognizer = prepare(store, settings, ready)?;
        let mut other = None;
        let before = Some(mem::take(&mut said)).filter(|s| !s.is_empty()).map(Sound::Heard);
        let parts = before.into_iter().chain(sound.iter()).map(|part| match part {
            Sound::Heard(samples) if !cancelled.load(Relaxed) => {
                said.extend(&samples);
                Some(samples)
            }
            Sound::Speak(new) => {
                other = Some(new);
                None
            }
            _ => None,
        });
        let transcript = recognizer.listen(parts, &mut |text| tell(language, text.clone()))?;
        match (transcript, other) {
            (Some(transcript), _) => return Ok((language, join(&transcript.words))),
            (None, Some(other)) => language = other,
            // cancelled: nobody asks for the text
            (None, None) => return Ok((language, String::new())),
        }
    }
}

/// The recognizer of the last time, if its models fit, or a new one.
fn prepare<'a>(store: &ModelStore, settings: Settings, ready: &'a mut Option<Recognizer>) -> jirlee_core::Result<&'a Recognizer> {
    // two models at once would take twice the memory
    let recognizer = match ready.take().map(|mut last| last.change(settings.clone()).map(|()| last)) {
        Some(Ok(last)) => last,
        _ => Recognizer::new(store, settings)?,
    };
    Ok(ready.insert(recognizer))
}

/// The sound up to a moment after the user has finished.
fn until_finished(sound: &Receiver<Sound>, cancelled: &AtomicBool) -> impl Iterator<Item = Sound> {
    let mut end: Option<Instant> = None;
    std::iter::from_fn(move || {
        loop {
            let left = end.map_or(DEAF, |end| end.saturating_duration_since(Instant::now()));
            if left.is_zero() || cancelled.load(Relaxed) {
                return None;
            }
            match sound.recv_timeout(left) {
                Ok(Sound::Finish) => end = Some(Instant::now() + TAIL),
                Ok(part) => return Some(part),
                Err(_) => return None,
            }
        }
    })
}

/// How loud speech is on a scale from 0 (a quiet room) to 1 (a loud voice).
pub(super) fn loudness(samples: &[f32]) -> f32 {
    const QUIET: f32 = -52.0;
    const LOUD: f32 = -14.0;
    let power = samples.iter().map(|s| s * s).sum::<f32>() / samples.len().max(1) as f32;
    let decibels = 10.0 * power.max(1e-12).log10();
    ((decibels - QUIET) / (LOUD - QUIET)).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_is_quiet_and_a_voice_is_not() {
        assert_eq!(loudness(&[]), 0.0);
        assert_eq!(loudness(&[0.0; 800]), 0.0);
        let voice: Vec<f32> = (0..800).map(|i| (i as f32 * 0.1).sin() * 0.1).collect();
        assert!((0.5..0.9).contains(&loudness(&voice)), "{}", loudness(&voice));
        assert_eq!(loudness(&[1.0; 800]), 1.0);
    }

    #[test]
    fn a_microphone_that_goes_on_does_not_keep_it_from_ending() {
        let (sender, sound) = mpsc::channel();
        sender.send(Sound::Finish).unwrap();
        thread::spawn(move || {
            while sender.send(Sound::Heard(vec![0.0])).is_ok() {
                thread::sleep(Duration::from_millis(1));
            }
        });
        let start = Instant::now();
        assert!(until_finished(&sound, &AtomicBool::new(false)).count() > 0);
        assert!((TAIL..TAIL * 3).contains(&start.elapsed()), "{:?}", start.elapsed());
    }

    #[test]
    fn the_last_word_is_still_heard_after_the_key_is_let_go() {
        let (sender, sound) = mpsc::channel();
        for part in [Sound::Heard(vec![1.0]), Sound::Speak(Language::Kurmanji), Sound::Finish, Sound::Heard(vec![2.0])] {
            sender.send(part).unwrap();
        }
        let start = Instant::now();
        let cancelled = AtomicBool::new(false);
        let all = [Sound::Heard(vec![1.0]), Sound::Speak(Language::Kurmanji), Sound::Heard(vec![2.0])];
        assert_eq!(until_finished(&sound, &cancelled).collect::<Vec<_>>(), all);
        assert!(start.elapsed() < DEAF, "it ends soon after");
        cancelled.store(true, Relaxed);
        sender.send(Sound::Heard(vec![3.0])).unwrap();
        assert_eq!(until_finished(&sound, &cancelled).count(), 0);
    }
}
