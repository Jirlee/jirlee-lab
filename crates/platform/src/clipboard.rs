//! The clipboard.

use arboard::{LinuxClipboardKind, SetExtLinux as _};

use crate::Result;

/// Holds the text that other programs paste. It is gone when this is dropped, unless the desktop has
/// a clipboard manager.
pub struct Clipboard {
    clipboard: arboard::Clipboard,
}

impl std::fmt::Debug for Clipboard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Clipboard").finish_non_exhaustive()
    }
}

impl Clipboard {
    /// Connects to the desktop's clipboard.
    pub fn new() -> Result<Clipboard> {
        Ok(Clipboard { clipboard: arboard::Clipboard::new()? })
    }

    /// Offers a text for Ctrl + V.
    pub fn copy(&mut self, text: &str) -> Result<()> {
        Ok(self.clipboard.set_text(text)?)
    }

    /// Offers a text for [`Keyboard::paste`](crate::Keyboard::paste): some programs, terminals above
    /// all, take what Shift + Insert pastes from the selection instead of the clipboard.
    pub fn offer(&mut self, text: &str) -> Result<()> {
        self.copy(text)?;
        // not every Wayland desktop has a selection
        let _ = self.clipboard.set().clipboard(LinuxClipboardKind::Primary).text(text);
        Ok(())
    }
}
