//! The microphone, through the `PulseAudio` protocol that `PipeWire` speaks as well.

use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::Duration;
use std::{fmt, thread};

use futures::executor;
use jirlee_core::SAMPLE_RATE;
use pulseaudio::protocol::port_info::PortAvailable;
use pulseaudio::protocol::stream::{BufferAttr, StreamFlags};
use pulseaudio::protocol::{self, RecordStreamParams, SampleSpec, SourceInfo};
use pulseaudio::{Client, ClientError, RecordStream};

use crate::{Error, Result};

/// How much sound arrives at a time: 40 ms, short enough for a picture that follows the voice.
const CHUNK: usize = SAMPLE_RATE / 25;

const BYTES: usize = size_of::<f32>();

/// A microphone that is recording. It stops when this is dropped.
pub struct Microphone {
    name: String,
    _stream: RecordStream,
    _client: Client,
}

impl fmt::Debug for Microphone {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Microphone").finish_non_exhaustive()
    }
}

impl Microphone {
    /// Begins to record. `heard` gets 16 kHz mono sound on another thread.
    pub fn open(mut heard: impl FnMut(Vec<f32>) + Send + 'static) -> Result<Microphone> {
        let client = connect()?;
        let source = choose(&client)?;
        let name = name(&source);
        let params = RecordStreamParams {
            sample_spec: SampleSpec { format: protocol::SampleFormat::Float32Le, channels: 1, sample_rate: SAMPLE_RATE as u32 },
            channel_map: protocol::ChannelMap::mono(),
            source_index: Some(source.index),
            buffer_attr: BufferAttr { fragment_size: (CHUNK * BYTES) as u32, ..Default::default() },
            flags: StreamFlags { adjust_latency: true, ..Default::default() },
            ..Default::default()
        };
        let sink = move |data: &[u8]| {
            let samples = data.as_chunks::<BYTES>().0.iter().map(|bytes| f32::from_le_bytes(*bytes));
            heard(samples.collect());
        };
        let stream = executor::block_on(client.create_record_stream(params, sink)).map_err(refused)?;
        Ok(Microphone { name, _stream: stream, _client: client })
    }

    /// Its name, as the desktop shows it.
    pub fn name(&self) -> &str {
        &self.name
    }
}

/// The microphone that would be used now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// Its name, as the desktop shows it.
    pub name: String,
    /// It is switched off in the settings of the desktop and brings only silence.
    pub muted: bool,
}

/// Looks for a microphone without recording.
pub fn find() -> Result<Found> {
    let source = choose(&connect()?)?;
    Ok(Found { name: name(&source), muted: source.muted })
}

fn name(source: &SourceInfo) -> String {
    source.description.as_ref().unwrap_or(&source.name).to_string_lossy().into_owned()
}

fn connect() -> Result<Client> {
    Client::from_env(c"Jirlee Lab").map_err(|_| Error::NoSoundServer)
}

/// The default microphone, or any other when that one is unplugged. What loudspeakers play can be
/// recorded too and looks like a microphone, but is none.
fn choose(client: &Client) -> Result<SourceInfo> {
    let sources = executor::block_on(client.list_sources()).map_err(refused)?;
    let default = executor::block_on(client.source_info_by_name(protocol::DEFAULT_SOURCE.to_owned())).ok().map(|s| s.index);
    let usable = sources.into_iter().filter(is_usable);
    let source = usable.min_by_key(|s| Some(s.index) != default).ok_or(Error::NoMicrophone)?;
    Ok(source)
}

fn is_usable(source: &SourceInfo) -> bool {
    let plugged_in = source.ports.is_empty() || source.ports.iter().any(|p| p.available != PortAvailable::No);
    source.monitor_of_sink_index.is_none() && plugged_in
}

fn refused(error: ClientError) -> Error {
    match error {
        ClientError::Io(_) | ClientError::Disconnected => Error::NoSoundServer,
        e => Error::Microphone(e.to_string()),
    }
}

/// Keeps looking for the microphone until it is dropped.
#[derive(Debug)]
pub struct Watch {
    // the thread ends when this is gone
    _alive: Sender<()>,
}

impl Watch {
    /// Calls `changed` on another thread, once now and then whenever something has changed.
    pub fn start(mut changed: impl FnMut(Result<Found>) + Send + 'static) -> Watch {
        const PAUSE: Duration = Duration::from_secs(2);
        let (alive, end) = mpsc::channel();
        thread::spawn(move || {
            let mut last = None;
            loop {
                let now = find();
                let summary = format!("{now:?}");
                if last.as_ref() != Some(&summary) {
                    changed(now);
                    last = Some(summary);
                }
                if end.recv_timeout(PAUSE) != Err(RecvTimeoutError::Timeout) {
                    return;
                }
            }
        });
        Watch { _alive: alive }
    }
}
