//! What the user chose in the settings.

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::dictation::{TalkKey, TalkMode};
use crate::{Error, Language, Result, files};

/// Light or dark.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Appearance {
    /// As the desktop is.
    System,
    /// Always light.
    Light,
    /// Always dark: black and red are the colours of the app.
    #[default]
    Dark,
}

/// When what was said can be seen on the screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WordsOnScreen {
    /// Always, also on screenshots.
    Always,
    /// Until somebody takes a screenshot, as far as that can be noticed.
    #[default]
    UntilScreenshot,
    /// Never while speaking, and afterwards only under the mouse.
    Never,
}

/// Every choice in the settings. Kept as JSON; anything missing in the file has its default.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Preferences {
    /// The language of the interface.
    pub interface: Language,
    /// The language spoken when dictating.
    pub speech: Language,
    /// Light or dark.
    pub appearance: Appearance,
    /// The key that starts a dictation.
    pub talk_key: TalkKey,
    /// Whether that key is held or tapped.
    pub talk_mode: TalkMode,
    /// Put the text where the cursor is. Otherwise it only goes to the clipboard.
    pub paste: bool,
    /// Mute the loudspeaker while listening.
    pub hush: bool,
    /// Remember what was dictated.
    pub history: bool,
    /// When what was said can be seen.
    pub words_on_screen: WordsOnScreen,
    /// The user has dictated something before and knows how it works.
    pub has_dictated: bool,
}

impl Default for Preferences {
    fn default() -> Preferences {
        Preferences {
            interface: Language::default(),
            speech: Language::default(),
            appearance: Appearance::default(),
            talk_key: TalkKey::default(),
            talk_mode: TalkMode::default(),
            paste: true,
            hush: false,
            history: true,
            words_on_screen: WordsOnScreen::default(),
            has_dictated: false,
        }
    }
}

impl Preferences {
    /// Reads the file. Whatever is missing in it or makes no sense has its default: the app must still start.
    pub fn load(path: &Path) -> Preferences {
        let Ok(data) = fs::read(path) else { return Preferences::default() };
        let Ok(chosen) = serde_json::from_slice::<Map<String, Value>>(&data) else {
            files::set_aside(path);
            return Preferences::default();
        };
        // one at a time, so that a value of a later version does not take the others with it
        chosen.into_iter().fold(Preferences::default(), |preferences, choice| {
            let with = serde_json::to_value(&preferences).map(|mut all| {
                all[choice.0] = choice.1;
                all
            });
            with.and_then(serde_json::from_value).unwrap_or(preferences)
        })
    }

    /// Writes the file.
    pub fn save(&self, path: &Path) -> Result<()> {
        let data = serde_json::to_vec_pretty(self).map_err(|e| Error::io(path)(e.into()))?;
        files::replace(path, &data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preferences_survive_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("preferences.json");
        assert_eq!(Preferences::load(&path), Preferences::default());
        let chosen =
            Preferences { interface: Language::Kurmanji, talk_key: TalkKey::F9, paste: false, words_on_screen: WordsOnScreen::Never, ..Preferences::default() };
        chosen.save(&path).unwrap();
        assert_eq!(Preferences::load(&path), chosen);
    }

    #[test]
    fn a_file_of_another_version_keeps_what_it_can() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("preferences.json");
        fs::write(&path, r#"{"talk-key": "thumb", "speech": "kmr", "from-the-future": 1}"#).unwrap();
        assert_eq!(Preferences::load(&path), Preferences { speech: Language::Kurmanji, ..Preferences::default() });
        fs::write(&path, "{").unwrap();
        assert_eq!(Preferences::load(&path), Preferences::default());
        assert!(dir.path().join("preferences.json.damaged").exists(), "nothing the user wrote is lost");
    }
}
