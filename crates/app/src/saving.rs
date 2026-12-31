//! Saves texts in a file that the user chooses.

use std::{fs, thread};

use jirlee_core::{Language, document};
use slint::Global as _;

use crate::app::{self, App};
use crate::ui::{self, Paper, Said};

/// What a file with several texts is called at first.
const SEVERAL: &str = "Jirlee Lab";
/// How many words of a text make its name.
const WORDS: usize = 5;

/// Asks where, and writes the texts there, one below the other. `language` is the one of the first text.
pub fn save(app: &App, paper: Paper, language: Language, texts: Vec<String>) {
    let labels = ui::Saving::get(&app.window);
    let (label, extension) = match paper {
        Paper::Pdf => (labels.get_as_pages(), "pdf"),
        Paper::Txt => (labels.get_as_text(), "txt"),
    };
    let name = match &texts[..] {
        [only] => name(only),
        _ => SEVERAL.into(),
    };
    thread::spawn(move || {
        let texts: Vec<&str> = texts.iter().map(|text| text.trim()).collect();
        let result = jirlee_platform::files::choose_place(&label, &format!("{name}.{extension}")).and_then(|place| {
            let Some(place) = place else { return Ok(false) };
            let content = match paper {
                Paper::Pdf => document::pdf(&name, language, &texts),
                Paper::Txt => (texts.join("\n\n") + "\n").into_bytes(),
            };
            fs::write(place, content)?;
            Ok(true)
        });
        let said = match result {
            Ok(true) => Said::Saved,
            // the user changed their mind
            Ok(false) => return,
            Err(e) => {
                eprintln!("jirlee-lab: {e}");
                Said::NotSaved
            }
        };
        app::later(move |app| app.toast.say(app, said));
    });
}

/// The first words of a text, as the name of a file.
fn name(text: &str) -> String {
    let is_fine = |c: &char| c.is_alphanumeric() || matches!(c, ' ' | '-' | '\u{200c}');
    let words: Vec<String> = text.split_whitespace().take(WORDS).map(|word| word.chars().filter(is_fine).collect()).collect();
    let name: String = words.join(" ").trim().chars().take(60).collect();
    if name.is_empty() { SEVERAL.into() } else { name }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_called_like_the_beginning_of_its_text() {
        assert_eq!(name("سڵاو، ئەمڕۆ ڕۆژێکی زۆر خۆشە و دەچم"), "سڵاو ئەمڕۆ ڕۆژێکی زۆر خۆشە");
        assert_eq!(name("../../etc/passwd: a\nb"), "etcpasswd a b");
        assert_eq!(name(" ?! "), SEVERAL);
        assert!(name(&"x".repeat(5000)).len() <= 60);
    }
}
