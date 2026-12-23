//! Command-line entry point for Reweave.

mod providers;

use std::{
    io::{self, Write},
    path::PathBuf,
    process::ExitCode,
};

use clap::{Parser, Subcommand};
use providers::directory::Capture;
use reweave_engine::Engine;
use reweave_model::verify::verify_forest;
use reweave_report::inspect::{inspect_json, inspect_text};

#[derive(Parser)]
#[command(
    name = "reweave",
    version,
    about = "Review source changes across refactors"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Show extracted entities, ownership and parser diagnostics.
    Inspect {
        /// File or directory to inspect.
        path: PathBuf,
        /// Emit a machine-readable description.
        #[arg(long)]
        json: bool,
        #[command(flatten)]
        capture: Capture,
    },
}

fn main() -> ExitCode {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(e) => {
            return if e.print().is_err() || e.use_stderr() {
                ExitCode::FAILURE
            } else {
                ExitCode::SUCCESS
            };
        }
    };
    match run(cli.command) {
        Ok(code) => ExitCode::from(code),
        Err(message) => {
            eprintln!("reweave: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(command: Command) -> Result<u8, String> {
    let mut engine = Engine::new().map_err(|e| e.to_string())?;
    match command {
        Command::Inspect {
            path,
            json,
            capture,
        } => {
            let snapshot = capture.read(&path)?;
            let forest = engine.inspect(&snapshot);
            let errors = verify_forest(&forest);
            let text = if json {
                inspect_json(&snapshot, &engine.profile_id(), &forest, &errors) + "\n"
            } else {
                inspect_text(&snapshot, &forest, &errors)
            };
            io::stdout()
                .lock()
                .write_all(text.as_bytes())
                .map_err(|e| e.to_string())?;
            Ok(if errors.is_empty() { 0 } else { 2 })
        }
    }
}
