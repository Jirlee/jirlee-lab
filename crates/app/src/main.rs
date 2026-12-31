//! Jirlee Lab for the desktop: speak Kurdish, and the text appears where the cursor is.

mod app;
mod dictation;
mod emblem;
mod pages;
mod panel;
mod privacy;
mod saving;
mod toast;
mod ui;
mod work;

use std::env;
use std::process::ExitCode;

use jirlee_platform::instance::{Instance, Request};

const HELP: &str = "\
Jirlee Lab: voice typing in Kurdish, on your own computer

Usage: jirlee-lab [COMMAND]

Commands:
  toggle     Begin to dictate, or finish; for a keyboard shortcut of the desktop
  cancel     Throw the running dictation away

Options:
  --hidden   Start in the background, without the window
  --version  Show the version
  --help     Show this text
";

fn main() -> ExitCode {
    let mut hidden = false;
    let mut request = Request::Show;
    for argument in env::args().skip(1) {
        match argument.as_str() {
            "toggle" => request = Request::Toggle,
            "cancel" => request = Request::Cancel,
            "--hidden" => hidden = true,
            "--help" | "-h" => {
                print!("{HELP}");
                return ExitCode::SUCCESS;
            }
            "--version" | "-V" => {
                println!("jirlee-lab {}", env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("jirlee-lab: unknown argument {other:?}\n\n{HELP}");
                return ExitCode::from(2);
            }
        }
    }
    let instance = match Instance::claim(request) {
        Ok(Some(instance)) => instance,
        // the app that was already running does it
        Ok(None) => return ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("jirlee-lab: {e}");
            return ExitCode::FAILURE;
        }
    };
    if request == Request::Cancel {
        return ExitCode::SUCCESS;
    }
    match app::run(&instance, request, hidden) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("jirlee-lab: {e}");
            ExitCode::FAILURE
        }
    }
}
