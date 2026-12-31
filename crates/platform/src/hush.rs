//! Silence while somebody speaks.

use std::ffi::{CStr, CString};
use std::io::BufReader;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::Duration;
use std::{fmt, fs};

use jirlee_core::{files, paths};
use pulseaudio::protocol::{
    self, AuthParams, AuthReply, Command, CommandReply, GetSinkInfo, MAX_VERSION, Prop, Props, ProtocolError, SetClientNameReply, SetDeviceMuteParams, SinkInfo,
};

use crate::{Error, Result};

/// Keeps the loudspeaker muted until it is dropped, so that music does not get into the microphone.
pub struct Hush {
    server: Server,
    loudspeaker: CString,
}

impl fmt::Debug for Hush {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Hush").field("loudspeaker", &self.loudspeaker).finish_non_exhaustive()
    }
}

impl Hush {
    /// Mutes the loudspeaker. One that the user has muted stays as it is, now and later.
    pub fn start() -> Result<Option<Hush>> {
        let mut server = Server::connect()?;
        let default = GetSinkInfo { index: None, name: Some(protocol::DEFAULT_SINK.to_owned()) };
        let sink: SinkInfo = server.ask(&Command::GetSinkInfo(default))?;
        if sink.muted {
            return Ok(None);
        }
        // noted first: if this program is killed now, the next start gives the sound back
        let _ = files::replace(&note(), sink.name.as_bytes());
        server.mute(&sink.name, true)?;
        Ok(Some(Hush { server, loudspeaker: sink.name }))
    }

    /// Gives the sound back when this program was killed while the loudspeaker was muted.
    pub fn recover() -> Result<()> {
        let Ok(loudspeaker) = fs::read(note()) else { return Ok(()) };
        let loudspeaker = CString::new(loudspeaker).unwrap_or_default();
        Server::connect()?.mute(&loudspeaker, false)?;
        Ok(fs::remove_file(note())?)
    }
}

impl Drop for Hush {
    fn drop(&mut self) {
        // fails when the loudspeaker or the sound server is gone; then the note stays for the next start
        if self.server.mute(&self.loudspeaker, false).is_ok() {
            let _ = fs::remove_file(note());
        }
    }
}

/// Holds the name of the loudspeaker while it is muted.
fn note() -> PathBuf {
    paths::state_dir().join("muted-loudspeaker")
}

/// A connection for the few commands that the client of the `pulseaudio` crate does not offer.
struct Server {
    socket: BufReader<UnixStream>,
    version: u16,
    sent: u32,
}

impl Server {
    fn connect() -> Result<Server> {
        const PATIENCE: Duration = Duration::from_secs(1);
        let path = pulseaudio::socket_path_from_env().ok_or(Error::NoSoundServer)?;
        let socket = UnixStream::connect(path).map_err(|_| Error::NoSoundServer)?;
        socket.set_read_timeout(Some(PATIENCE))?;
        socket.set_write_timeout(Some(PATIENCE))?;
        let mut server = Server { socket: BufReader::new(socket), version: MAX_VERSION, sent: 0 };

        let cookie = pulseaudio::cookie_path_from_env().and_then(|path| std::fs::read(path).ok()).unwrap_or_default();
        let auth = AuthParams { version: MAX_VERSION, supports_shm: false, supports_memfd: false, cookie };
        let reply: AuthReply = server.ask(&Command::Auth(auth))?;
        server.version = reply.version.min(MAX_VERSION);
        let mut about = Props::new();
        about.set(Prop::ApplicationName, CString::from(c"Jirlee Lab"));
        let _: SetClientNameReply = server.ask(&Command::SetClientName(about))?;
        Ok(server)
    }

    fn send(&mut self, command: &Command) -> Result<()> {
        self.sent += 1;
        protocol::write_command_message(self.socket.get_mut(), self.sent, command, self.version).map_err(refused)
    }

    fn ask<R: CommandReply>(&mut self, question: &Command) -> Result<R> {
        self.send(question)?;
        protocol::read_reply_message(&mut self.socket, self.version).map(|(_, reply)| reply).map_err(refused)
    }

    fn mute(&mut self, loudspeaker: &CStr, mute: bool) -> Result<()> {
        self.send(&Command::SetSinkMute(SetDeviceMuteParams { device_index: None, device_name: Some(loudspeaker.to_owned()), mute }))?;
        protocol::read_ack_message(&mut self.socket).map(|_| ()).map_err(refused)
    }
}

#[expect(clippy::needless_pass_by_value, reason = "it is used with `map_err`")]
fn refused(error: ProtocolError) -> Error {
    Error::Loudspeaker(error.to_string())
}
