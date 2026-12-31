//! Reads audio and video files as 16 kHz mono sound.

use std::fs::File;
use std::io::{ErrorKind, Read};
use std::path::Path;
use std::process::{Command, Stdio};

use symphonia::core::audio::{AudioBufferRef, Signal as _};
use symphonia::core::codecs::Decoder;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::{FormatReader, Packet};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::probe::Hint;
use symphonia::default::{get_codecs, get_probe};
use tinyasr::lid::{RATES, resample};

use crate::{Error, Result, SAMPLE_RATE};

/// Reads the sound of a file: WAV, MP3, AAC, FLAC, Vorbis and common video files directly, anything
/// else (Opus voice notes) through ffmpeg if it is installed.
pub fn load(path: &Path) -> Result<Vec<f32>> {
    let file = File::open(path).map_err(Error::io(path))?;
    match SoundTrack::find(file, path).and_then(SoundTrack::read) {
        Some(sound) => Ok(sound),
        None => ffmpeg(path),
    }
}

/// The first track of a file that can be decoded. In a film that is seldom the first of all.
struct SoundTrack {
    file: Box<dyn FormatReader>,
    decoder: Box<dyn Decoder>,
    number: u32,
}

impl SoundTrack {
    /// None when the file is in no format known here, or holds no sound.
    fn find(file: File, path: &Path) -> Option<SoundTrack> {
        let mut hint = Hint::new();
        path.extension().and_then(|extension| extension.to_str()).map(|extension| hint.with_extension(extension));
        let stream = MediaSourceStream::new(Box::new(file), Default::default());
        let file = get_probe().format(&hint, stream, &Default::default(), &Default::default()).ok()?.format;
        let (number, decoder) = file.tracks().iter().find_map(|track| {
            let decoder = get_codecs().make(&track.codec_params, &Default::default()).ok()?;
            Some((track.id, decoder))
        })?;
        Some(SoundTrack { file, decoder, number })
    }

    /// All of its sound. None when there is none, or it breaks off in a way that ffmpeg may understand better.
    fn read(mut self) -> Option<Vec<f32>> {
        let mut sound = None;
        while let Some(packet) = self.next_packet()? {
            match self.decoder.decode(&packet) {
                Ok(piece) => {
                    let rate = piece.spec().rate;
                    if !RATES.contains(&rate) {
                        return None;
                    }
                    sound.get_or_insert_with(|| Resampler::new(rate)).push(mono(&piece));
                }
                // one bad packet is a click, not the end
                Err(SymphoniaError::DecodeError(_)) => {}
                Err(_) => return None,
            }
        }
        sound.map(Resampler::finish).filter(|sound| !sound.is_empty())
    }

    /// The next packet of this track, or `Some(None)` at the end of the file, also of one that was cut off.
    fn next_packet(&mut self) -> Option<Option<Packet>> {
        loop {
            match self.file.next_packet() {
                Ok(packet) if packet.track_id() == self.number => return Some(Some(packet)),
                Ok(_) => {}
                Err(SymphoniaError::IoError(_) | SymphoniaError::ResetRequired) => return Some(None),
                Err(_) => return None,
            }
        }
    }
}

/// The mean of all channels.
fn mono(piece: &AudioBufferRef) -> impl Iterator<Item = f32> + use<> {
    let mut samples = piece.make_equivalent::<f32>();
    piece.convert(&mut samples);
    let channels = samples.spec().channels.count().max(1);
    let mut sum = samples.chan(0).to_vec();
    for channel in 1..channels {
        sum.iter_mut().zip(samples.chan(channel)).for_each(|(sum, sample)| *sum += sample);
    }
    sum.into_iter().map(move |sample| sample / channels as f32)
}

/// Brings sound to 16 kHz while it arrives, so that hours of it never lie in the memory as they were.
struct Resampler {
    rate: usize,
    /// Begins with a whole second of the recording.
    waiting: Vec<f32>,
    /// The first second that waits is finished and only there because the next one depends on it.
    overlaps: bool,
    done: Vec<f32>,
}

impl Resampler {
    /// How many seconds are worked on at a time.
    const PIECE: usize = 30;

    fn new(rate: u32) -> Resampler {
        Resampler { rate: rate as usize, waiting: Vec::new(), overlaps: false, done: Vec::new() }
    }

    fn push(&mut self, samples: impl Iterator<Item = f32>) {
        if self.rate == SAMPLE_RATE {
            self.done.extend(samples);
            return;
        }
        self.waiting.extend(samples);
        let seconds = self.waiting.len() / self.rate;
        if seconds >= Self::PIECE {
            // the last second depends on what is still to come
            self.resample(seconds * self.rate, SAMPLE_RATE);
            self.waiting.drain(..(seconds - 2) * self.rate);
            self.overlaps = true;
        }
    }

    fn resample(&mut self, samples: usize, without: usize) {
        let new = resample(&self.waiting[..samples], self.rate as u32, SAMPLE_RATE as u32);
        let from = if self.overlaps { SAMPLE_RATE } else { 0 };
        self.done.extend(new.get(from..new.len().saturating_sub(without)).unwrap_or_default());
    }

    fn finish(mut self) -> Vec<f32> {
        self.resample(self.waiting.len(), 0);
        self.done
    }
}

/// Lets ffmpeg read the file, which knows every format there is.
fn ffmpeg(path: &Path) -> Result<Vec<f32>> {
    // as an address, so that no name is taken for an option or for a place on the internet
    let mut address = std::ffi::OsString::from("file:");
    address.push(path);
    let mut command = Command::new("ffmpeg");
    command.args(["-nostdin", "-loglevel", "quiet", "-i"]).arg(address);
    command.args(["-vn", "-f", "f32le", "-ac", "1", "-ar"]).arg(SAMPLE_RATE.to_string()).arg("pipe:1");
    command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());

    let mut child = command.spawn().map_err(|e| match e.kind() {
        ErrorKind::NotFound => Error::FfmpegMissing(path.to_path_buf()),
        _ => Error::io("ffmpeg")(e),
    })?;
    let sound = child.stdout.take().map_or(Ok(Vec::new()), samples);
    let ended = child.wait().map_err(Error::io("ffmpeg"))?;
    match sound {
        Ok(sound) if ended.success() && !sound.is_empty() => Ok(sound),
        _ => Err(Error::UnreadableAudio(path.to_path_buf())),
    }
}

/// Takes in samples as they come, because hours of them would not fit into the memory twice.
fn samples(mut pipe: impl Read) -> std::io::Result<Vec<f32>> {
    const PIECE: usize = 1 << 16;
    let (mut sound, mut bytes) = (Vec::new(), Vec::with_capacity(PIECE));
    while pipe.by_ref().take(PIECE as u64).read_to_end(&mut bytes)? > 0 {
        sound.extend(bytes.as_chunks().0.iter().map(|sample| f32::from_le_bytes(*sample)));
        bytes.clear();
    }
    Ok(sound)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 16-bit WAV file of one second.
    fn wav(rate: u32, channels: u16, sample: impl Fn(u32, u16) -> i16) -> Vec<u8> {
        let data: Vec<u8> = (0..rate).flat_map(|i| (0..channels).map(move |c| (i, c))).flat_map(|(i, c)| sample(i, c).to_le_bytes()).collect();
        let mut out = b"RIFF".to_vec();
        out.extend((36 + data.len() as u32).to_le_bytes());
        out.extend(b"WAVEfmt \x10\0\0\0\x01\0");
        out.extend(channels.to_le_bytes());
        out.extend(rate.to_le_bytes());
        out.extend((rate * u32::from(channels) * 2).to_le_bytes());
        out.extend((channels * 2).to_le_bytes());
        out.extend(b"\x10\0data");
        out.extend((data.len() as u32).to_le_bytes());
        out.extend(data);
        out
    }

    #[test]
    fn stereo_is_mixed_and_brought_to_16_khz() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.wav");
        std::fs::write(&path, wav(48_000, 2, |_, channel| if channel == 0 { 16_384 } else { 0 })).unwrap();
        let sound = load(&path).unwrap();
        assert!(sound.len().abs_diff(SAMPLE_RATE) < 10, "{} samples", sound.len());
        assert!((sound[SAMPLE_RATE / 2] - 0.25).abs() < 0.01, "the middle of 0.5 and 0");
    }

    #[test]
    fn pieces_give_the_same_as_the_whole() {
        for rate in [8_000, 44_100, 48_000] {
            let whole: Vec<f32> = (0..rate * 65 + 1234).map(|i| (i as f32 * 0.05).sin()).collect();
            let mut pieces = Resampler::new(rate);
            for piece in whole.chunks(4321) {
                pieces.push(piece.iter().copied());
            }
            let (pieces, whole) = (pieces.finish(), resample(&whole, rate, SAMPLE_RATE as u32));
            assert_eq!(pieces.len(), whole.len(), "{rate}");
            assert!(pieces.iter().zip(&whole).all(|(a, b)| (a - b).abs() < 1e-4), "{rate}");
        }
    }

    /// One element of a Matroska file.
    fn element(id: &[u8], content: &[u8]) -> Vec<u8> {
        [id, &[0x08], &(content.len() as u32).to_be_bytes(), content].concat()
    }

    #[test]
    fn the_sound_of_a_film_is_found_behind_the_picture() {
        let track = |number: u8, kind: u8, codec: &str, more: Vec<u8>| {
            element(
                b"\xAE",
                &[element(b"\xD7", &[number]), element(b"\x73\xC5", &[number]), element(b"\x83", &[kind]), element(b"\x86", codec.as_bytes()), more].concat(),
            )
        };
        let sound = [element(b"\xB5", &48_000f32.to_be_bytes()), element(b"\x9F", &[1])].concat();
        let picture = [element(b"\xB0", &[64]), element(b"\xBA", &[64])].concat();
        let tracks = [track(1, 1, "V_VP8", element(b"\xE0", &picture)), track(2, 2, "A_MPEG/L3", element(b"\xE1", &sound))].concat();
        // MP3 of 48 kHz with 128 kbit/s: a header, and nothing but silence
        let mut frame = vec![0; 384];
        frame[..4].copy_from_slice(b"\xFF\xFB\x94\xC4");
        let block = |track: u8, data: &[u8]| element(b"\xA3", &[&[0x80 | track, 0, 0, 0x80], data].concat());
        let cluster = [element(b"\xE7", &[0]), block(1, b"a picture"), block(2, &frame).repeat(50)].concat();
        let info = element(b"\x2A\xD7\xB1", &[0x0F, 0x42, 0x40]);
        let film = [
            element(b"\x1A\x45\xDF\xA3", &element(b"\x42\x82", b"matroska")),
            element(
                b"\x18\x53\x80\x67",
                &[element(b"\x15\x49\xA9\x66", &info), element(b"\x16\x54\xAE\x6B", &tracks), element(b"\x1F\x43\xB6\x75", &cluster)].concat(),
            ),
        ];
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("film.mkv");
        std::fs::write(&path, film.concat()).unwrap();
        let sound = SoundTrack::find(File::open(&path).unwrap(), &path).and_then(SoundTrack::read).expect("without ffmpeg");
        assert_eq!(sound.len(), 50 * 1152 / 3);
    }

    #[test]
    fn a_recording_that_was_cut_off_is_still_read() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.wav");
        let whole = wav(16_000, 1, |i, _| (i % 100) as i16);
        std::fs::write(&path, &whole[..whole.len() / 2]).unwrap();
        assert!(load(&path).unwrap().len() > SAMPLE_RATE / 3);
    }

    #[test]
    fn a_missing_file_says_so() {
        assert!(matches!(load(Path::new("/nowhere/a.wav")), Err(Error::Io { .. })));
    }
}
