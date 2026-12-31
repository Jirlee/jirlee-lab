//! The desktop's own dialogs for files, and its file manager.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;

use ashpd::desktop::ResponseError;
use ashpd::desktop::file_chooser::{FileFilter, SelectedFiles};
use futures::executor;

use crate::Result;

/// Lets the user choose recordings. Empty when they change their mind. Waits for the dialog, so not
/// for the interface's thread.
pub fn choose_recordings(title: &str, kind: &str) -> Result<Vec<PathBuf>> {
    let filter = FileFilter::new(kind).mimetype("audio/*").mimetype("video/*").mimetype("application/ogg");
    let request = SelectedFiles::open_file().title(title).multiple(true).modal(true).filter(filter);
    let answer = executor::block_on(async { request.send().await?.response() });
    match answer {
        Ok(files) => Ok(files.uris().iter().filter_map(|uri| path(uri.as_str())).collect()),
        Err(ashpd::Error::Response(ResponseError::Cancelled)) => Ok(Vec::new()),
        Err(e) => Err(e.into()),
    }
}

/// Lets the user choose where to save a file that will be called `name` unless they change it. `None` when
/// they change their mind. Waits for the dialog, so not for the interface's thread.
pub fn choose_place(title: &str, name: &str) -> Result<Option<PathBuf>> {
    let request = SelectedFiles::save_file().title(title).current_name(name).modal(true);
    let answer = executor::block_on(async { request.send().await?.response() });
    match answer {
        Ok(files) => Ok(files.uris().first().and_then(|uri| path(uri.as_str()))),
        Err(ashpd::Error::Response(ResponseError::Cancelled)) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// Opens a folder or a web address with the program the user has for it.
pub fn open(target: impl AsRef<Path>) -> Result<()> {
    let mut child = Command::new("xdg-open").arg(target.as_ref()).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
    // somebody has to ask how it ended, or it stays in the process list
    thread::spawn(move || child.wait());
    Ok(())
}

/// The path in a `file://` address, in which every unusual byte is written as `%` and two digits.
fn path(uri: &str) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStringExt as _;

    let mut rest = uri.strip_prefix("file://")?.as_bytes();
    let mut bytes = Vec::with_capacity(rest.len());
    while let Some((&first, tail)) = rest.split_first() {
        let decoded = (first == b'%').then(|| tail.get(..2)).flatten();
        let decoded = decoded.and_then(|hex| u8::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok());
        bytes.push(decoded.unwrap_or(first));
        rest = if decoded.is_some() { &tail[2..] } else { tail };
    }
    Some(PathBuf::from(std::ffi::OsString::from_vec(bytes)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kurdish_file_names_come_out_of_addresses() {
        assert_eq!(path("file:///home/a/%D8%AF%DB%95%D9%86%DA%AF%201.mp3"), Some(PathBuf::from("/home/a/دەنگ 1.mp3")));
        assert_eq!(path("file:///100%"), Some(PathBuf::from("/100%")));
        assert_eq!(path("https://example.org/a.mp3"), None);
    }
}
