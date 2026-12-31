//! Measures how many words the app gets wrong, on recordings whose text is known.
//!
//! ```text
//! cargo run --release --example evaluate -- MODELS_FOLDER ckb|kmr|ckb,kmr,en|... SAMPLES_FOLDER...
//! ```
//!
//! Each samples folder holds recordings and a `refs.tsv` with a line for each:
//! `file name <TAB> language code <TAB> what is said`.

use std::error::Error;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use jirlee_core::models::ModelStore;
use jirlee_core::recognition::{LanguageChoice, Recognizer, Settings, join};
use jirlee_core::{Language, SAMPLE_RATE, media};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let (Some(models), Some(codes)) = (args.next(), args.next()) else {
        return Err("usage: evaluate MODELS_FOLDER LANGUAGE[,LANGUAGE...] SAMPLES_FOLDER...".into());
    };
    let languages = codes.split(',').map(Language::from_code).collect::<Option<Vec<_>>>().ok_or("unknown language")?;
    let language = if let [only] = languages[..] { LanguageChoice::Fixed(only) } else { LanguageChoice::Detect(languages) };
    let recognizer = Recognizer::new(&ModelStore::new(models), Settings { language, ..Settings::default() })?;
    for folder in args.map(PathBuf::from) {
        println!("{}: {}", folder.display(), measure(&recognizer, &folder)?);
    }
    Ok(())
}

fn measure(recognizer: &Recognizer, folder: &Path) -> Result<String, Box<dyn Error>> {
    let verbose = std::env::var_os("VERBOSE").is_some();
    let (mut words, mut letters) = (Rate::default(), Rate::default());
    let (mut clips, mut right_language, mut samples, mut spent) = (0, 0, 0, Duration::ZERO);
    for line in std::fs::read_to_string(folder.join("refs.tsv"))?.lines() {
        let [name, code, said] = line.split('\t').collect::<Vec<_>>()[..] else { continue };
        let audio = media::load(&folder.join(name))?;
        let started = Instant::now();
        let transcript = recognizer.transcribe(&audio, &mut |_| ControlFlow::Continue(()))?;
        spent += started.elapsed();
        let written = join(&transcript.words);
        if verbose {
            println!("{name} [{:?}]\n  said:    {said}\n  written: {written}", transcript.language);
        }
        let (said, written) = (normal(said), normal(&written));
        words.add(&said.split(' ').collect::<Vec<_>>(), &written.split_whitespace().collect::<Vec<_>>());
        letters.add(&said.replace(' ', "").chars().collect::<Vec<_>>(), &written.replace(' ', "").chars().collect::<Vec<_>>());
        clips += 1;
        right_language += usize::from(transcript.language.code() == code);
        samples += audio.len();
    }
    let seconds = samples as f64 / SAMPLE_RATE as f64;
    let speed = seconds / spent.as_secs_f64();
    Ok(format!(
        "WER {:.1} %, CER {:.1} %, language right {right_language}/{clips}, {seconds:.0} s of sound at {speed:.0}x real time",
        words.percent(),
        letters.percent()
    ))
}

/// Without case, punctuation and the different ways to type one letter.
fn normal(text: &str) -> String {
    let text = text.to_lowercase().replace("ه\u{200c}", "ە");
    let kept = text.chars().map(|c| match c {
        'ي' | 'ى' => 'ی',
        'ك' => 'ک',
        'ھ' => 'ه',
        '٠'..='٩' => char::from(b'0' + (c as u32 - '٠' as u32) as u8),
        c if c.is_alphanumeric() => c,
        '\'' | '’' => '\'',
        _ => ' ',
    });
    kept.collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ")
}

#[derive(Default)]
struct Rate {
    wrong: usize,
    all: usize,
}

impl Rate {
    fn add<T: PartialEq>(&mut self, said: &[T], written: &[T]) {
        self.wrong += distance(said, written);
        self.all += said.len();
    }

    fn percent(&self) -> f64 {
        100.0 * self.wrong as f64 / self.all.max(1) as f64
    }
}

/// How many insertions, deletions and replacements turn `a` into `b`.
fn distance<T: PartialEq>(a: &[T], b: &[T]) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut diagonal = std::mem::replace(&mut row[0], i + 1);
        for (j, y) in b.iter().enumerate() {
            let best = (row[j] + 1).min(row[j + 1] + 1).min(diagonal + usize::from(x != y));
            diagonal = std::mem::replace(&mut row[j + 1], best);
        }
    }
    row[b.len()]
}
