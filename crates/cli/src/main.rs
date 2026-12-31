//! `jirlee-cli`: writes down recordings and manages the model files.

mod models;
mod transcribe;

use std::error::Error;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use jirlee_core::models::ModelStore;
use jirlee_core::paths;

/// Turns speech into text on this computer. Sorani Kurdish unless told otherwise.
#[derive(Parser)]
#[command(name = "jirlee-cli", version)]
struct Cli {
    /// Folder with the model files
    #[arg(long, global = true, env = "JIRLEE_MODELS", value_name = "FOLDER")]
    models_dir: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Write down audio or video files
    Transcribe(transcribe::Args),
    /// List, download, import or remove language models
    #[command(subcommand)]
    Models(models::Command),
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let store = ModelStore::new(cli.models_dir.unwrap_or_else(paths::models_dir));
    let result = match cli.command {
        Command::Transcribe(args) => transcribe::run(&store, &args),
        Command::Models(command) => models::run(&store, command),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        // the reader of our output has seen enough (`| head`)
        Err(e) if is_broken_pipe(e.as_ref()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn is_broken_pipe(error: &(dyn Error + 'static)) -> bool {
    error.downcast_ref::<std::io::Error>().is_some_and(|e| e.kind() == std::io::ErrorKind::BrokenPipe)
}
