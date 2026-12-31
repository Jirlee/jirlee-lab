//! Being asked to end from outside.

use std::thread;

use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
use signal_hook::iterator::Signals;

use crate::Result;

/// Calls `end` on another thread when the user logs out, presses Ctrl + C or ends the program some other
/// friendly way, instead of ending it at once.
pub fn when_asked_to_end(end: impl FnOnce() + Send + 'static) -> Result<()> {
    let mut signals = Signals::new([SIGHUP, SIGINT, SIGTERM])?;
    thread::spawn(move || {
        if signals.forever().next().is_some() {
            end();
        }
    });
    Ok(())
}
