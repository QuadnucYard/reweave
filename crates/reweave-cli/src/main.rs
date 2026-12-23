//! Command-line entry point for Reweave.

mod args;
mod diff;
mod output;
mod providers;

use std::{
    io::{self, Write},
    process::ExitCode,
};

use args::{Cli, Command};
use clap::Parser;
use reweave_engine::Engine;
use reweave_model::verify::verify_forest;
use reweave_report::inspect::{inspect_json, inspect_text};

fn main() -> ExitCode {
    let failure = if std::env::args_os().any(|arg| arg == "--exit-code") {
        ExitCode::from(2)
    } else {
        ExitCode::FAILURE
    };
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(e) => {
            return if e.print().is_err() || e.use_stderr() {
                failure
            } else {
                ExitCode::SUCCESS
            };
        }
    };
    match run(cli.command) {
        Ok(code) => ExitCode::from(code),
        Err((verify, message)) => {
            eprintln!("reweave: {message}");
            if verify { ExitCode::from(2) } else { failure }
        }
    }
}

fn run(command: Command) -> Result<u8, (bool, String)> {
    let mut engine = Engine::new().map_err(|e| (false, e.to_string()))?;
    match command {
        Command::Diff(args) => diff::run(&mut engine, args),
        Command::Inspect {
            path,
            json,
            capture,
        } => {
            let snapshot = capture.read(&path).map_err(|e| (false, e))?;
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
                .map_err(|e| (false, e.to_string()))?;
            Ok(if errors.is_empty() { 0 } else { 2 })
        }
    }
}
