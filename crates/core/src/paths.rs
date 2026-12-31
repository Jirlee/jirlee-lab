//! Where the app keeps its files, following the XDG standard on Linux.

use std::path::PathBuf;

use directories::ProjectDirs;

const APP: &str = "jirlee-lab";

fn project() -> Option<ProjectDirs> {
    ProjectDirs::from("", "", APP)
}

/// The folder for model files, usually `~/.local/share/jirlee-lab/models`.
pub fn models_dir() -> PathBuf {
    project().map_or_else(|| PathBuf::from("models"), |p| p.data_dir().join("models"))
}

/// What the user chose in the settings, usually `~/.config/jirlee-lab/preferences.json`.
pub fn preferences_file() -> PathBuf {
    project().map_or_else(|| PathBuf::from("preferences.json"), |p| p.config_dir().join("preferences.json"))
}

/// The folder for what the app remembers by itself, usually `~/.local/state/jirlee-lab`.
pub fn state_dir() -> PathBuf {
    project().and_then(|p| p.state_dir().map(PathBuf::from)).unwrap_or_default()
}

/// Earlier dictations, encrypted. Usually `~/.local/state/jirlee-lab/history.sealed`.
pub fn history_file() -> PathBuf {
    state_dir().join("history.sealed")
}

/// The key to them on a desktop that has no place for passwords, usually `~/.local/share/jirlee-lab/history.key`.
pub fn key_file() -> PathBuf {
    project().map_or_else(|| PathBuf::from("history.key"), |p| p.data_dir().join("history.key"))
}

/// The user's own names and rewriting rules, usually `~/.config/jirlee-lab/words.txt`.
pub fn words_file() -> PathBuf {
    project().map_or_else(|| PathBuf::from("words.txt"), |p| p.config_dir().join("words.txt"))
}
