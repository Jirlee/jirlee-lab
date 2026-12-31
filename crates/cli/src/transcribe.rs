//! `jirlee-cli transcribe`

use std::error::Error;
use std::fs;
use std::io::{self, IsTerminal, Write};
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};

use clap::ValueEnum;
use jirlee_core::media::{self, Format, Style};
use jirlee_core::models::ModelStore;
use jirlee_core::recognition::{LanguageChoice, Recognizer, Settings, join};
use jirlee_core::text::WordList;
use jirlee_core::{Error as CoreError, Language, paths};

#[derive(clap::Args)]
pub struct Args {
    /// Audio or video files
    #[arg(required = true, value_name = "FILE")]
    files: Vec<PathBuf>,
    /// Language spoken: ckb (Sorani), kmr (Kurmanji) or en (English); a list such as ckb,en to
    /// detect it among those, or "auto" for all that are installed
    #[arg(short, long, default_value = "ckb", value_parser = parse_language)]
    lang: Spoken,
    /// Write these files instead of printing the text
    #[arg(short, long, value_enum, value_delimiter = ',')]
    format: Vec<FormatArg>,
    /// Where to write them [default: next to each recording]
    #[arg(short, long, value_name = "FOLDER", requires = "format")]
    output_dir: Option<PathBuf>,
    /// How much a subtitle shows at a time
    #[arg(long, value_enum, default_value_t = StyleArg::Standard)]
    style: StyleArg,
    /// Your names and "heard = written" rules [default: words.txt in the settings folder]
    #[arg(long, value_name = "FILE")]
    words: Option<PathBuf>,
}

#[derive(Clone, Debug, PartialEq)]
enum Spoken {
    Auto,
    Chosen(LanguageChoice),
}

#[derive(Clone, Copy, ValueEnum)]
enum FormatArg {
    Txt,
    Pdf,
    Srt,
    Vtt,
    Lrc,
    Json,
}

impl From<FormatArg> for Format {
    fn from(format: FormatArg) -> Format {
        match format {
            FormatArg::Txt => Format::Txt,
            FormatArg::Pdf => Format::Pdf,
            FormatArg::Srt => Format::Srt,
            FormatArg::Vtt => Format::Vtt,
            FormatArg::Lrc => Format::Lrc,
            FormatArg::Json => Format::Json,
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
enum StyleArg {
    /// One line of about 42 characters
    Standard,
    /// One short line, for vertical video
    Short,
    /// One word
    Words,
}

impl From<StyleArg> for Style {
    fn from(style: StyleArg) -> Style {
        match style {
            StyleArg::Standard => Style::Line,
            StyleArg::Short => Style::ShortLine,
            StyleArg::Words => Style::Word,
        }
    }
}

fn parse_language(text: &str) -> Result<Spoken, String> {
    if text.eq_ignore_ascii_case("auto") {
        return Ok(Spoken::Auto);
    }
    let languages = text.split(',').map(crate::models::parse_language).collect::<Result<Vec<_>, _>>()?;
    Ok(Spoken::Chosen(match languages[..] {
        [only] => LanguageChoice::Fixed(only),
        _ => LanguageChoice::Detect(languages),
    }))
}

pub fn run(store: &ModelStore, args: &Args) -> Result<(), Box<dyn Error>> {
    let language = match &args.lang {
        Spoken::Auto => LanguageChoice::Detect(store.languages()),
        Spoken::Chosen(choice) => choice.clone(),
    };
    let settings = Settings { language, words: read_words(args.words.as_deref())? };
    let recognizer = Recognizer::new(store, settings).map_err(with_advice)?;
    let mut failures = 0;
    for file in &args.files {
        match one_file(&recognizer, file, args) {
            Ok(()) => {}
            Err(e) if crate::is_broken_pipe(e.as_ref()) => return Err(e),
            // the other files are still worth doing
            Err(e) => {
                eprintln!("error: {e}");
                failures += 1;
            }
        }
    }
    match failures {
        0 => Ok(()),
        n => Err(format!("{n} of {} files failed", args.files.len()).into()),
    }
}

fn one_file(recognizer: &Recognizer, file: &Path, args: &Args) -> Result<(), Box<dyn Error>> {
    let audio = media::load(file)?;
    let show = io::stderr().is_terminal();
    let transcript = recognizer.transcribe(&audio, &mut |done| {
        if show {
            eprint!("\r{} {:3.0} %", file.display(), done * 100.0);
        }
        ControlFlow::Continue(())
    });
    if show {
        eprint!("\r\x1b[K"); // clears the progress line
    }
    let transcript = transcript?;
    if transcript.words.is_empty() {
        return Err(CoreError::NoSpeech(file.to_path_buf()).into());
    }
    if args.format.is_empty() {
        writeln!(io::stdout(), "{}", join(&transcript.words))?;
        return Ok(());
    }
    let folder = args.output_dir.as_deref().or(file.parent()).unwrap_or(Path::new(""));
    let mut formats: Vec<Format> = Vec::new();
    for format in args.format.iter().copied().map(Format::from) {
        if !formats.contains(&format) {
            formats.push(format);
        }
    }
    for path in media::export(file, folder, &transcript, args.style.into(), &formats)? {
        writeln!(io::stdout(), "{}", path.display())?;
    }
    Ok(())
}

/// A file that was named must be there; the one in the settings folder may be missing.
fn read_words(named: Option<&Path>) -> Result<WordList, Box<dyn Error>> {
    let path = named.map_or_else(paths::words_file, Path::to_path_buf);
    match fs::read_to_string(&path) {
        Ok(text) => Ok(WordList::parse(&text)),
        Err(e) if named.is_none() && e.kind() == io::ErrorKind::NotFound => Ok(WordList::default()),
        Err(e) => Err(format!("{}: {e}", path.display()).into()),
    }
}

/// Says which command helps when a model is missing.
fn with_advice(error: CoreError) -> Box<dyn Error> {
    let code = match error {
        CoreError::ModelMissing(language) => language.code(),
        CoreError::NoModels => Language::default().code(),
        _ => return error.into(),
    };
    format!("{error}\nTo get it, run: jirlee-cli models download {code}").into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_are_fixed_detected_or_chosen_among() {
        assert_eq!(parse_language("ckb"), Ok(Spoken::Chosen(LanguageChoice::Fixed(Language::Sorani))));
        assert_eq!(parse_language("AUTO"), Ok(Spoken::Auto));
        assert_eq!(parse_language("ckb,en"), Ok(Spoken::Chosen(LanguageChoice::Detect(vec![Language::Sorani, Language::English]))));
        assert!(parse_language("ku").unwrap_err().contains("ckb"), "it says which Kurdish codes there are");
        assert!(parse_language("ckb,").is_err());
    }
}
