//! The clipboard.

use arboard::{GetExtLinux as _, LinuxClipboardKind, SetExtLinux as _};

use crate::Result;

/// Holds the text that other programs paste. It is gone when this is dropped, unless the desktop has
/// a clipboard manager.
pub struct Clipboard {
    clipboard: arboard::Clipboard,
    /// The newest text of ours.
    ours: String,
}

impl std::fmt::Debug for Clipboard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Clipboard").finish_non_exhaustive()
    }
}

impl Clipboard {
    /// Connects to the desktop's clipboard.
    pub fn new() -> Result<Clipboard> {
        Ok(Clipboard { clipboard: arboard::Clipboard::new()?, ours: String::new() })
    }

    /// Offers a text for Ctrl + V.
    pub fn copy(&mut self, text: &str) -> Result<()> {
        text.clone_into(&mut self.ours);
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

    /// Takes our text back, unless something else has been copied since. An empty text replaces it: when there
    /// is nothing at all, the clipboard manager of the desktop brings back what it has seen last.
    pub fn forget(&mut self) -> Result<()> {
        for kind in [LinuxClipboardKind::Clipboard, LinuxClipboardKind::Primary] {
            if self.clipboard.get().clipboard(kind).text().is_ok_and(|text| text == self.ours) {
                self.clipboard.set().clipboard(kind).text("")?;
            }
        }
        self.ours.clear();
        Ok(())
    }
}
