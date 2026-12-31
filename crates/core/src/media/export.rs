//! Writes a transcript into files: as text, as pages and as subtitles.

use std::ffi::OsString;
use std::fs::File;
use std::io::{ErrorKind, Write as _};
use std::path::{Path, PathBuf};

use serde::Serialize;

use super::subtitles::{Cue, Style, cues};
use crate::recognition::{Transcript, join};
use crate::text::reads_right_to_left;
use crate::{Error, Result, document};

/// A kind of file to write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// Plain text.
    Txt,
    /// Pages to print or to send.
    Pdf,
    /// SubRip subtitles.
    Srt,
    /// WebVTT subtitles.
    Vtt,
    /// Synced lyrics.
    Lrc,
    /// The subtitles with their times, for other programs.
    Json,
}

impl Format {
    /// The file name extension.
    pub fn extension(self) -> &'static str {
        match self {
            Format::Txt => "txt",
            Format::Pdf => "pdf",
            Format::Srt => "srt",
            Format::Vtt => "vtt",
            Format::Lrc => "lrc",
            Format::Json => "json",
        }
    }
}

/// Writes one file per format into `folder`, named after `recording`, and says where. A file that
/// is already there is never written over.
pub fn export(recording: &Path, folder: &Path, transcript: &Transcript, style: Style, formats: &[Format]) -> Result<Vec<PathBuf>> {
    if transcript.words.is_empty() {
        return Err(Error::NoSpeech(recording.to_path_buf()));
    }
    let name = recording.file_stem().unwrap_or("transcript".as_ref());
    let cues = cues(&transcript.words, style);
    let content = |format| match format {
        Format::Txt => (join(&transcript.words) + "\n").into_bytes(),
        Format::Pdf => document::pdf(&name.to_string_lossy(), transcript.language, &[&join(&transcript.words)]),
        Format::Srt => srt(&cues).into_bytes(),
        Format::Vtt => vtt(&cues).into_bytes(),
        Format::Lrc => lrc(&cues).into_bytes(),
        Format::Json => json(&cues),
    };
    formats.iter().map(|format| write(&folder.join(name), format.extension(), &content(*format))).collect()
}

/// Writes a new file: `a.srt`, or if there is one `a (2).srt`, and so on.
fn write(base: &Path, extension: &str, content: &[u8]) -> Result<PathBuf> {
    let name = |copy: u32| {
        let mut name = OsString::from(base);
        name.push(if copy == 1 { format!(".{extension}") } else { format!(" ({copy}).{extension}") });
        PathBuf::from(name)
    };
    for path in (1..).map(name) {
        match File::create_new(&path) {
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            file => return file.and_then(|mut file| file.write_all(content)).map(|()| path.clone()).map_err(Error::io(path)),
        }
    }
    unreachable!("the numbers do not come to an end")
}

/// With a byte order mark and the line ends of Windows, for televisions and old players.
fn srt(cues: &[Cue]) -> String {
    let entry = |(number, cue): (u32, &Cue)| format!("{number}\r\n{} --> {}\r\n{}\r\n\r\n", clock(cue.start, ','), clock(cue.end, ','), directed(&cue.text));
    std::iter::once("\u{feff}".to_owned()).chain((1..).zip(cues).map(entry)).collect()
}

fn vtt(cues: &[Cue]) -> String {
    let entry = |cue: &Cue| format!("\n{} --> {}\n{}\n", clock(cue.start, '.'), clock(cue.end, '.'), directed(&cue.text));
    std::iter::once("WEBVTT\n".to_owned()).chain(cues.iter().map(entry)).collect()
}

fn lrc(cues: &[Cue]) -> String {
    let line = |cue: &Cue| {
        let seconds = cue.start / 1000;
        format!("[{:02}:{:02}.{:02}]{}\n", seconds / 60, seconds % 60, cue.start % 1000 / 10, cue.text)
    };
    cues.iter().map(line).collect()
}

fn json(cues: &[Cue]) -> Vec<u8> {
    /// Times in seconds.
    #[derive(Serialize)]
    struct Row<'a> {
        start: f64,
        end: f64,
        text: &'a str,
    }
    let rows: Vec<Row> = cues.iter().map(|cue| Row { start: f64::from(cue.start) / 1000.0, end: f64::from(cue.end) / 1000.0, text: &cue.text }).collect();
    serde_json::to_vec_pretty(&rows).expect("numbers and text can always be written")
}

/// A time as subtitles write it, such as `01:02:03,450`.
fn clock(milliseconds: u32, point: char) -> String {
    let seconds = milliseconds / 1000;
    format!("{:02}:{:02}:{:02}{point}{:03}", seconds / 3600, seconds / 60 % 60, seconds % 60, milliseconds % 1000)
}

/// Says that a line is to be read from the right. Players take every line for a left-to-right one, and
/// put the full stop of a Sorani sentence on the wrong side.
fn directed(line: &str) -> String {
    if reads_right_to_left(line) { format!("\u{202b}{line}\u{202c}") } else { line.to_owned() }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::{Language, Word};

    fn cue(text: &str) -> Vec<Cue> {
        vec![Cue { start: 1000, end: 3_661_500, text: text.into() }]
    }

    fn transcript(text: &str) -> Transcript {
        let words = text.split_whitespace().map(|text| Word { text: text.into(), start: 0.0, end: 1.0, join: false }).collect();
        Transcript { language: Language::Sorani, words }
    }

    #[test]
    fn every_format_has_its_own_times() {
        assert_eq!(srt(&cue("Silav.")), "\u{feff}1\r\n00:00:01,000 --> 01:01:01,500\r\nSilav.\r\n\r\n");
        assert_eq!(vtt(&cue("Silav.")), "WEBVTT\n\n00:00:01.000 --> 01:01:01.500\nSilav.\n");
        assert_eq!(lrc(&cue("Silav.")), "[00:01.00]Silav.\n");
        let read: serde_json::Value = serde_json::from_slice(&json(&cue("\"Silav\""))).unwrap();
        assert_eq!(read, serde_json::json!([{ "start": 1.0, "end": 3661.5, "text": "\"Silav\"" }]));
    }

    #[test]
    fn sorani_subtitles_are_marked_as_right_to_left() {
        assert!(srt(&cue("سڵاو لە هەمووان.")).contains("\u{202b}سڵاو لە هەمووان.\u{202c}"));
        assert!(!srt(&cue("Silav li hemûyan.")).contains('\u{202b}'));
    }

    #[test]
    fn a_file_that_is_there_is_never_written_over() {
        let dir = tempfile::tempdir().unwrap();
        let run = || export(Path::new("/music/a.b.wav"), dir.path(), &transcript("سڵاو"), Style::Line, &[Format::Txt]).unwrap().remove(0);
        let (first, second) = (run(), run());
        fs::write(&second, "ڕاستکراوەتەوە").unwrap();
        let third = run();
        assert_eq!([&first, &second, &third].map(|path| path.file_name().unwrap()), ["a.b.txt", "a.b (2).txt", "a.b (3).txt"]);
        assert_eq!(fs::read_to_string(&second).unwrap(), "ڕاستکراوەتەوە");
        assert_eq!(fs::read_to_string(&third).unwrap(), "سڵاو\n");
    }

    #[test]
    fn a_transcript_can_become_pages() {
        let dir = tempfile::tempdir().unwrap();
        let files = export(Path::new("a.wav"), dir.path(), &transcript("سڵاو لە هەمووان"), Style::Line, &[Format::Pdf]).unwrap();
        assert!(fs::read(&files[0]).unwrap().starts_with(b"%PDF-"));
    }

    #[test]
    fn silence_is_reported_and_writes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let result = export(Path::new("a.wav"), dir.path(), &transcript(""), Style::Line, &[Format::Srt]);
        assert!(matches!(result, Err(Error::NoSpeech(_))));
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }
}
