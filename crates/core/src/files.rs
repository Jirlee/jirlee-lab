//! Writing files so that a crash or a power cut never leaves half of one.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use crate::{Error, Result};

/// Puts `data` in place of the file, creating its folder. Only the user's own account may read it.
pub fn replace(path: &Path, data: &[u8]) -> Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(Error::io(folder))?;
    }
    let mut new = path.as_os_str().to_owned();
    new.push(".new");
    let new = Path::new(&new);
    let write = || {
        let mut out = OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(new)?;
        out.write_all(data)?;
        // a power cut after the renaming must not find an empty file
        out.sync_all()?;
        fs::rename(new, path)
    };
    write().map_err(|e| {
        let _ = fs::remove_file(new);
        Error::io(path)(e)
    })
}

/// Gives a file that cannot be understood another name, so that the next [`replace`] does not destroy it.
pub(crate) fn set_aside(path: &Path) {
    let mut other = path.as_os_str().to_owned();
    other.push(".damaged");
    // when even this fails, there is nothing left to try
    let _ = fs::rename(path, other);
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    #[test]
    fn files_are_replaced_whole_and_private() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("new folder/a.json");
        for text in ["first, which is longer", "second"] {
            replace(&path, text.as_bytes()).unwrap();
            assert_eq!(fs::read_to_string(&path).unwrap(), text);
        }
        assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1, "nothing is left behind");
    }
}
