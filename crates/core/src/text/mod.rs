//! Text rules that do not depend on audio.

mod corrections;
mod direction;
mod spelling;
mod words;

pub use corrections::{Correction, corrections};
pub use direction::reads_right_to_left;
pub use spelling::mentions;
pub use words::WordList;
