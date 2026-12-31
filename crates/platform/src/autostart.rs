//! Starting together with the desktop.

use std::path::{Path, PathBuf};
use std::{env, fs, io};

use crate::{APP_ID, Result};

fn file() -> io::Result<PathBuf> {
    let config = env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute());
    let config = config.or_else(|| env::home_dir().map(|home| home.join(".config")));
    let config = config.ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "there is no home folder"))?;
    Ok(config.join("autostart").join(format!("{APP_ID}.desktop")))
}

/// Whether the app starts with the desktop.
pub fn is_enabled() -> bool {
    file().is_ok_and(|f| f.exists())
}

/// Turns it on or off.
pub fn set(enabled: bool) -> Result<()> {
    let file = file()?;
    if enabled {
        // inside an AppImage the program itself lies in a folder that is gone after it ends
        let program = env::var_os("APPIMAGE").map_or_else(env::current_exe, |path| Ok(PathBuf::from(path)))?;
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::write(file, entry(&program))?;
    } else if file.exists() {
        fs::remove_file(file)?;
    }
    Ok(())
}

fn entry(program: &Path) -> String {
    let mut quoted = String::new();
    for c in program.display().to_string().chars() {
        // the rules of the desktop entry specification: once for the quotes, once for the file
        match c {
            '"' | '`' | '$' => quoted.extend(['\\', '\\', c]),
            '\\' => quoted.push_str(r"\\\\"),
            '%' => quoted.push_str("%%"),
            _ => quoted.push(c),
        }
    }
    format!("[Desktop Entry]\nType=Application\nName=Jirlee Lab\nIcon={APP_ID}\nExec=\"{quoted}\" --hidden\nX-GNOME-Autostart-enabled=true\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_program_is_found_whatever_its_folder_is_called() {
        let line = |path: &str| entry(Path::new(path)).lines().find(|l| l.starts_with("Exec=")).unwrap().to_owned();
        assert_eq!(line("/opt/Jirlee Lab/jirlee-lab"), r#"Exec="/opt/Jirlee Lab/jirlee-lab" --hidden"#);
        assert_eq!(line("/opt/100%/a$b"), r#"Exec="/opt/100%%/a\\$b" --hidden"#);
    }
}
