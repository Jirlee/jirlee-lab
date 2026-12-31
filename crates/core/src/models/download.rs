//! Downloads model files: resumes where it stopped, tries a second source, checks every byte.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{Read, Seek as _, Write};
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Duration;

use ureq::Agent;
use ureq::tls::TlsConfig;

use super::catalogue::ModelFile;
use super::store::{ModelStore, git_blob_id};
use crate::{Error, Language, Result};

/// Where Telegram and the author of its engine publish the models. Whichever answers will do: the checksums
/// say whether a file is the right one.
const SOURCES: [&str; 2] = [
    "https://raw.githubusercontent.com/dkaraush/tinyasr/39021c5372df3d311c9968583c60331e03ab097b/models",
    "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models",
];

/// Tries in a row that bring nothing before giving up: about four minutes.
const MOST_FAILURES: u32 = 12;
/// A server may send this much more than expected before it is cut off.
const SLACK: u64 = 1 << 20;

/// How a download is getting on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    /// Bytes of this file that have arrived, out of its size.
    Received {
        /// The file.
        file: ModelFile,
        /// Bytes on the disk.
        bytes: u64,
    },
    /// Nothing arrives; the next try comes after this pause.
    Waiting {
        /// The file.
        file: ModelFile,
        /// Until the next try.
        pause: Duration,
    },
}

/// Fetches model files into a store.
pub struct Downloader<'a> {
    store: &'a ModelStore,
    agent: Agent,
    sources: Vec<String>,
    /// The first pause after a failed try; it doubles with each further one.
    pause: Duration,
}

impl<'a> Downloader<'a> {
    /// Downloads from the official sources.
    pub fn new(store: &'a ModelStore) -> Downloader<'a> {
        #[expect(deprecated, reason = "lacks post-quantum secrecy, which public files do not need, and saves 2 MB")]
        let crypto = Arc::new(rustls::crypto::ring::default_provider());
        let tls = TlsConfig::builder().unversioned_rustls_crypto_provider(crypto).build();
        let agent = Agent::config_builder()
            .tls_config(tls)
            .http_status_as_error(false)
            .user_agent(concat!("jirlee-lab/", env!("CARGO_PKG_VERSION")))
            .timeout_connect(Some(Duration::from_secs(20)))
            .timeout_recv_response(Some(Duration::from_secs(30)))
            .timeout_per_read(Some(Duration::from_secs(30)))
            .build()
            .into();
        Downloader { store, agent, sources: SOURCES.map(String::from).to_vec(), pause: Duration::from_secs(1) }
    }

    /// Fetches the files a language needs, skipping what is installed. Setting `cancel` stops it;
    /// what has arrived is kept for next time.
    pub fn fetch(&self, language: Language, cancel: &AtomicBool, report: &mut dyn FnMut(Progress)) -> Result<()> {
        ModelFile::needed_for(language).into_iter().try_for_each(|file| self.fetch_file(file, cancel, report))
    }

    fn fetch_file(&self, file: ModelFile, cancel: &AtomicBool, report: &mut dyn FnMut(Progress)) -> Result<()> {
        if self.store.has(file) {
            return Ok(());
        }
        let dir = self.store.dir();
        fs::create_dir_all(dir).map_err(Error::io(dir))?;
        let path = self.part(file);
        let mut part = claim(&path, cancel)?;
        if self.store.has(file) {
            // another download has brought it in the meantime
            return fs::remove_file(&path).map_err(Error::io(&path));
        }
        self.complete(file, &part, cancel, report)?;
        let mut data = Vec::new();
        part.rewind().and_then(|()| part.read_to_end(&mut data)).map_err(Error::io(&path))?;
        let is_whole = git_blob_id(&data) == file.git_blob;
        if is_whole {
            self.store.install(file, &data)?;
        }
        fs::remove_file(&path).map_err(Error::io(&path))?;
        if is_whole { Ok(()) } else { Err(Error::ChecksumMismatch(file.name.into())) }
    }

    /// Asks the servers until `part` is as long as the file.
    fn complete(&self, file: ModelFile, part: &File, cancel: &AtomicBool, report: &mut dyn FnMut(Progress)) -> Result<()> {
        let mut in_vain = 0;
        let mut pause = Duration::ZERO;
        while size_of(part) < file.download_size {
            if !pause.is_zero() {
                report(Progress::Waiting { file, pause });
                wait(pause, cancel)?;
            }
            let before = size_of(part);
            // after every try in vain it is the turn of the next source
            let source = &self.sources[in_vain as usize % self.sources.len()];
            let end = self.pull(source, file, part, cancel, report);
            if cancel.load(Relaxed) {
                return Err(Error::Cancelled);
            }
            in_vain = if size_of(part) > before { 0 } else { in_vain + 1 };
            match end {
                // a full drive gets no emptier by trying again
                Err(e @ Error::Io { .. }) => return Err(e),
                Err(e) if in_vain == MOST_FAILURES => return Err(e),
                Ok(()) if in_vain == MOST_FAILURES => return Err(failed(file, "the connection keeps closing")),
                _ => pause = self.pause * (1 << in_vain.min(5)),
            }
        }
        Ok(())
    }

    fn part(&self, file: ModelFile) -> PathBuf {
        self.store.dir().join(format!("{}.gz.part", file.name))
    }

    /// Asks one server for what is missing and writes it at the end of `part`.
    fn pull(&self, source: &str, file: ModelFile, mut part: &File, cancel: &AtomicBool, report: &mut dyn FnMut(Progress)) -> Result<()> {
        let empty = || part.set_len(0).map_err(Error::io(self.part(file)));
        let have = size_of(part);
        let mut request = self.agent.get(format!("{source}/{}.gz", file.name));
        if have > 0 {
            request = request.header("Range", format!("bytes={have}-"));
        }
        let mut response = request.call().map_err(|e| failed(file, e))?;
        let mut done = match response.status().as_u16() {
            206 => have,
            200 => {
                empty()?;
                0
            }
            416 => {
                empty()?;
                return Err(failed(file, "the unfinished file was unusable"));
            }
            status => return Err(failed(file, format!("the server answered {status}"))),
        };
        let mut body = response.body_mut().with_config().limit(u64::MAX).reader();
        let mut buffer = vec![0; 64 * 1024];
        while !cancel.load(Relaxed) {
            let read = body.read(&mut buffer).map_err(|e| failed(file, e))?;
            if read == 0 {
                break;
            }
            part.write_all(&buffer[..read]).map_err(Error::io(self.part(file)))?;
            done += read as u64;
            // whatever this is, it is not the file, and it must not take all the room there is
            if done > file.download_size + SLACK {
                empty()?;
                return Err(failed(file, "the server does not stop sending"));
            }
            report(Progress::Received { file, bytes: done });
        }
        Ok(())
    }
}

fn failed(file: ModelFile, reason: impl ToString) -> Error {
    Error::Download { file: file.name.into(), reason: reason.to_string() }
}

fn size_of(part: &File) -> u64 {
    part.metadata().map_or(0, |m| m.len())
}

/// Opens an unfinished file and keeps other downloads, also those of other programs, from writing into it.
/// One that has been stopped may take a moment to notice.
fn claim(path: &Path, cancel: &AtomicBool) -> Result<File> {
    loop {
        let part = OpenOptions::new().create(true).read(true).append(true).open(path).map_err(Error::io(path))?;
        match part.try_lock() {
            Err(TryLockError::WouldBlock) => wait(Duration::from_millis(100), cancel)?,
            // the one before may have deleted it when it was done
            Ok(()) if !is_at(&part, path) => {}
            // a drive that knows no locks has to do without
            Ok(()) | Err(TryLockError::Error(_)) => return Ok(part),
        }
    }
}

fn is_at(file: &File, path: &Path) -> bool {
    let id = |m: fs::Metadata| (m.dev(), m.ino());
    file.metadata().ok().map(id) == fs::metadata(path).ok().map(id)
}

/// Sleeps in short steps, so that cancelling takes effect at once.
fn wait(pause: Duration, cancel: &AtomicBool) -> Result<()> {
    const STEP: Duration = Duration::from_millis(100);
    let mut left = pause;
    while !left.is_zero() {
        if cancel.load(Relaxed) {
            return Err(Error::Cancelled);
        }
        let step = left.min(STEP);
        std::thread::sleep(step);
        left -= step;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;
    use std::sync::mpsc::{Receiver, channel};

    use flate2::{Compression, write::GzEncoder};

    use super::*;

    const MODEL: &[u8] = b"a model, unpacked";

    fn packed() -> Vec<u8> {
        let mut gz = GzEncoder::new(Vec::new(), Compression::default());
        gz.write_all(MODEL).unwrap();
        gz.finish().unwrap()
    }

    fn file(data: &[u8]) -> ModelFile {
        ModelFile { name: "ku.tzf", download_size: data.len() as u64, git_blob: git_blob_id(data).leak() }
    }

    /// A web server that answers each request with the next reply, and tells which range was asked.
    fn serve(replies: Vec<Vec<u8>>) -> (String, Receiver<Option<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let (asked, ranges) = channel();
        std::thread::spawn(move || {
            for reply in replies {
                let (mut stream, _) = listener.accept().unwrap();
                let lines = BufReader::new(stream.try_clone().unwrap()).lines().map(|l| l.unwrap()).take_while(|l| !l.is_empty());
                let range = lines.filter_map(|l| l.to_lowercase().strip_prefix("range: ").map(String::from)).last();
                asked.send(range).unwrap();
                stream.write_all(&reply).unwrap();
            }
        });
        (address, ranges)
    }

    fn reply(status: &str, length: usize, body: &[u8]) -> Vec<u8> {
        [format!("HTTP/1.1 {status}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n").as_bytes(), body].concat()
    }

    fn fetch(store: &ModelStore, source: String, file: ModelFile) -> Result<()> {
        let mut downloader = Downloader::new(store);
        (downloader.sources, downloader.pause) = (vec![source], Duration::ZERO);
        downloader.fetch_file(file, &AtomicBool::new(false), &mut |_| {})
    }

    #[test]
    fn a_broken_download_goes_on_where_it_stopped() {
        let (dir, data) = (tempfile::tempdir().unwrap(), packed());
        let store = ModelStore::new(dir.path());
        let (url, ranges) = serve(vec![reply("200 OK", data.len(), &data[..10]), reply("206 Partial Content", data.len() - 10, &data[10..])]);
        fetch(&store, url, file(&data)).unwrap();
        assert_eq!(ranges.iter().collect::<Vec<_>>(), [None, Some("bytes=10-".into())]);
        assert_eq!(fs::read(dir.path().join("ku.tzf")).unwrap(), MODEL);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1, "nothing is left behind");
    }

    #[test]
    fn two_downloads_do_not_write_into_the_same_file() {
        let (dir, data) = (tempfile::tempdir().unwrap(), packed());
        let store = ModelStore::new(dir.path());
        let first = claim(&dir.path().join("ku.tzf.gz.part"), &AtomicBool::new(false)).unwrap();
        let (url, ranges) = serve(vec![reply("200 OK", data.len(), &data)]);
        std::thread::scope(|threads| {
            let second = threads.spawn(|| fetch(&store, url, file(&data)));
            assert!(ranges.recv_timeout(Duration::from_millis(300)).is_err(), "it waits");
            drop(first);
            second.join().unwrap().unwrap();
        });
        assert_eq!(fs::read(dir.path().join("ku.tzf")).unwrap(), MODEL);
    }

    #[test]
    fn a_full_drive_is_not_taken_for_a_bad_connection() {
        let (dir, data) = (tempfile::tempdir().unwrap(), packed());
        let store = ModelStore::new(dir.path());
        // everything written to this device fails with "no space left"
        std::os::unix::fs::symlink("/dev/full", dir.path().join("ku.tzf.gz.part")).unwrap();
        let (url, _ranges) = serve(vec![reply("200 OK", data.len(), &data)]);
        assert!(matches!(fetch(&store, url, file(&data)), Err(Error::Io { .. })));
    }

    #[test]
    fn altered_bytes_are_never_installed() {
        let (dir, data) = (tempfile::tempdir().unwrap(), packed());
        let store = ModelStore::new(dir.path());
        let mut altered = data.clone();
        altered[12] ^= 1;
        let (url, _ranges) = serve(vec![reply("200 OK", data.len(), &altered)]);
        assert!(matches!(fetch(&store, url, file(&data)), Err(Error::ChecksumMismatch(_))));
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn a_server_that_refuses_is_given_up_on() {
        let dir = tempfile::tempdir().unwrap();
        let store = ModelStore::new(dir.path());
        let (url, ranges) = serve(vec![reply("404 Not Found", 0, b""); MOST_FAILURES as usize]);
        assert!(matches!(fetch(&store, url, file(&packed())), Err(Error::Download { .. })));
        assert_eq!(ranges.iter().count(), MOST_FAILURES as usize);
    }
}
