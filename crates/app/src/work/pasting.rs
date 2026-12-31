//! Puts finished texts where the cursor is, one after the other.

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use jirlee_platform::{Clipboard, Error, Keyboard, Result};

/// How long a window gets to fetch one text from the clipboard before the next one takes its place.
const FETCH: Duration = Duration::from_millis(250);

/// What became of a text that did not get to the cursor.
#[derive(Debug)]
pub enum Trouble {
    /// It is in the clipboard.
    OnlyCopied(Error),
    /// It is nowhere.
    Lost(Error, String),
}

/// The thread that pastes. The next dictation often begins while the text of the last one is on its way, and
/// each text must have the clipboard to itself.
#[derive(Debug)]
pub struct Pasting {
    texts: Sender<String>,
}

impl Pasting {
    /// `report` is called on that thread, and only when something goes wrong.
    pub fn new(keyboard: Arc<Keyboard>, report: impl Fn(Trouble) + Send + 'static) -> Pasting {
        let (texts, queue) = mpsc::channel();
        thread::spawn(move || work(&keyboard, &queue, &report));
        Pasting { texts }
    }

    /// Pastes this text after the ones before it.
    pub fn add(&self, text: String) {
        // the thread lives as long as the app
        let _ = self.texts.send(text);
    }
}

fn work(keyboard: &Keyboard, queue: &Receiver<String>, report: &impl Fn(Trouble)) {
    let mut clipboard = None;
    for text in queue {
        let free = keyboard.wait_until_free();
        if let Err(e) = offer(&mut clipboard, &text) {
            report(Trouble::Lost(e, text));
            continue;
        }
        match free.and_then(|()| keyboard.paste()) {
            Ok(()) => thread::sleep(FETCH),
            Err(e) => report(Trouble::OnlyCopied(e)),
        }
    }
}

/// The clipboard stays open between the texts, or they would vanish from it.
fn offer(clipboard: &mut Option<Clipboard>, text: &str) -> Result<()> {
    let open = match clipboard.take() {
        Some(open) => open,
        None => Clipboard::new()?,
    };
    clipboard.insert(open).offer(text)
}
