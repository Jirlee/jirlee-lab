//! `jirlee-cli models`

use std::error::Error;
use std::io::{self, IsTerminal, Write};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

use clap::Subcommand;
use jirlee_core::Language;
use jirlee_core::models::{Downloader, ModelFile, ModelStore, Progress};

#[derive(Subcommand)]
pub enum Command {
    /// Show the languages and which are installed
    List,
    /// Download the model of a language, such as ckb or en
    Download {
        /// Language codes
        #[arg(required = true, value_name = "LANGUAGE", value_parser = parse_language)]
        languages: Vec<Language>,
    },
    /// Take in model files you already have (.tzf.gz as published, or .tzf)
    Import {
        /// Model files
        #[arg(required = true, value_name = "FILE")]
        files: Vec<PathBuf>,
    },
    /// Delete the model of a language
    Remove {
        /// Language code
        #[arg(value_parser = parse_language)]
        language: Language,
    },
}

/// A language by its code, or a message that helps.
pub fn parse_language(code: &str) -> Result<Language, String> {
    Language::from_code(code).ok_or_else(|| match code {
        "ku" => "say which Kurdish: ckb (Sorani) or kmr (Kurmanji)".into(),
        _ => format!("unknown language {code:?}; there are ckb (Sorani), kmr (Kurmanji) and en (English)"),
    })
}

pub fn run(store: &ModelStore, command: Command) -> Result<(), Box<dyn Error>> {
    match command {
        Command::List => list(store),
        Command::Download { languages } => languages.into_iter().try_for_each(|l| download(store, l)),
        Command::Import { files } => import(store, files),
        Command::Remove { language } => remove(store, language),
    }
}

fn list(store: &ModelStore) -> Result<(), Box<dyn Error>> {
    let mut out = io::stdout().lock();
    writeln!(out, "Models in {}\n", store.dir().display())?;
    for language in Language::ALL {
        let missing: u64 = ModelFile::needed_for(language).into_iter().filter(|f| !store.has(*f)).map(|f| f.download_size).sum();
        let state = if missing == 0 { "installed".into() } else { format!("{} to download", megabytes(missing)) };
        // the native name comes last: right-to-left names would upset the columns
        writeln!(out, "{:4} {:20} {:20} {}", language.code(), language.english_name(), state, language.native_name())?;
    }
    Ok(())
}

fn download(store: &ModelStore, language: Language) -> Result<(), Box<dyn Error>> {
    if store.is_ready(language) {
        writeln!(io::stdout(), "{} is already installed", language.english_name())?;
        return Ok(());
    }
    let show = io::stderr().is_terminal();
    let mut report = |progress| {
        if !show {
            return;
        }
        match progress {
            Progress::Received { file, bytes } => eprint!("\r\x1b[K{}: {} of {}", file.name, megabytes(bytes), megabytes(file.download_size)),
            Progress::Waiting { file, pause } => eprint!("\r\x1b[K{}: no connection, trying again in {} s", file.name, pause.as_secs()),
        }
    };
    // Ctrl+C ends the program; what has arrived is kept and used next time
    let result = Downloader::new(store).fetch(language, &AtomicBool::new(false), &mut report);
    if show {
        eprint!("\r\x1b[K");
    }
    result?;
    writeln!(io::stdout(), "Installed {}", names(ModelFile::of(language)))?;
    Ok(())
}

fn import(store: &ModelStore, mut files: Vec<PathBuf>) -> Result<(), Box<dyn Error>> {
    // unpacked language models are tried out with the speech detector, so that one goes first
    files.sort_by_key(|f| !f.to_string_lossy().contains("silero_vad"));
    for path in files {
        let file = store.import(&path)?;
        writeln!(io::stdout(), "Installed {}", file.name)?;
    }
    Ok(())
}

fn remove(store: &ModelStore, language: Language) -> Result<(), Box<dyn Error>> {
    let file = ModelFile::of(language);
    if !store.has(file) {
        return Err(format!("no model is installed for {}", language.english_name()).into());
    }
    store.remove(file)?;
    writeln!(io::stdout(), "Removed {}", names(file))?;
    Ok(())
}

/// The languages of a model: Sorani and Kurmanji come and go together.
fn names(file: ModelFile) -> String {
    file.languages().map(Language::english_name).collect::<Vec<_>>().join(", ")
}

fn megabytes(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / 1e6)
}
