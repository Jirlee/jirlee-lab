//! One running app for each user, which later starts and `jirlee-lab toggle` talk to.

use std::io::{ErrorKind, Read as _, Write as _};
use std::net::Shutdown;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::Duration;
use std::{env, fs, thread};

use crate::Result;

/// What another start of the program asks the running one to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    /// Bring the window to the front.
    Show,
    /// Begin a dictation, or finish the one that runs.
    Toggle,
    /// Forget the dictation that runs.
    Cancel,
}

impl Request {
    const ALL: [Request; 3] = [Request::Show, Request::Toggle, Request::Cancel];

    fn word(self) -> &'static str {
        match self {
            Request::Show => "show",
            Request::Toggle => "toggle",
            Request::Cancel => "cancel",
        }
    }
}

/// The right to be the running app.
#[derive(Debug)]
pub struct Instance {
    listener: UnixListener,
    path: PathBuf,
}

impl Instance {
    /// Hands the request to the app that is already running. When there is none, the caller becomes it.
    pub fn claim(request: Request) -> Result<Option<Instance>> {
        // the runtime folder belongs to the user alone, unlike /tmp
        let folder = env::var_os("XDG_RUNTIME_DIR").map_or_else(jirlee_core::paths::state_dir, PathBuf::from);
        fs::create_dir_all(&folder)?;
        Self::claim_at(&folder.join("jirlee-lab.sock"), request)
    }

    fn claim_at(path: &Path, request: Request) -> Result<Option<Instance>> {
        match UnixStream::connect(path) {
            Ok(mut running) => {
                running.write_all(request.word().as_bytes())?;
                running.shutdown(Shutdown::Write)?;
                return Ok(None);
            }
            // left behind by an app that was killed
            Err(e) if e.kind() == ErrorKind::ConnectionRefused => fs::remove_file(path)?,
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
        Ok(Some(Instance { listener: UnixListener::bind(path)?, path: path.to_path_buf() }))
    }

    /// Reports requests on another thread from now on.
    pub fn serve(&self, asked: impl Fn(Request) + Send + 'static) -> Result<()> {
        let listener = self.listener.try_clone()?;
        thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let mut word = [0; 16];
                let _ = stream.set_read_timeout(Some(Duration::from_secs(1)));
                let read = stream.read(&mut word).unwrap_or(0);
                if let Some(request) = Request::ALL.into_iter().find(|r| r.word().as_bytes() == &word[..read]) {
                    asked(request);
                }
            }
        });
        Ok(())
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    #[test]
    fn a_second_start_asks_the_first_one() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.sock");
        let first = Instance::claim_at(&path, Request::Show).unwrap().unwrap();
        let (sender, requests) = mpsc::channel();
        first.serve(move |r| sender.send(r).unwrap()).unwrap();
        for request in Request::ALL {
            assert!(Instance::claim_at(&path, request).unwrap().is_none());
            assert_eq!(requests.recv_timeout(Duration::from_secs(5)), Ok(request));
        }
    }

    #[test]
    fn an_app_that_was_killed_does_not_block_the_next() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.sock");
        drop(UnixListener::bind(&path).unwrap());
        assert!(path.exists());
        assert!(Instance::claim_at(&path, Request::Show).unwrap().is_some());
        assert!(!path.exists());
    }
}
