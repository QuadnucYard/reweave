//! Command-line entry point for Reweave.

use std::process::ExitCode;

use clap::Command;

fn main() -> ExitCode {
    let command = Command::new("reweave")
        .version(env!("CARGO_PKG_VERSION"))
        .about("Review source changes across refactors")
        .arg_required_else_help(true);

    match command.try_get_matches() {
        Ok(_) => ExitCode::SUCCESS,
        Err(message) => {
            // Reweave reserves status 2 for blocked operations and failed verification.
            if message.print().is_err() || message.use_stderr() {
                ExitCode::FAILURE
            } else {
                ExitCode::SUCCESS
            }
        }
    }
}
