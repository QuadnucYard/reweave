//! Terminal output: optional pager handoff.

use std::{
    io::{self, ErrorKind, IsTerminal, Write},
    process::{Command, Stdio},
};

use crate::args::When;

/// Runs the configured pager and writes `text` to it. Returns `Ok(false)` when
/// no usable pager exists so the caller can write directly instead.
fn page(text: &str) -> Result<bool, String> {
    let Some((program, args)) = pager_command() else {
        return Ok(false);
    };
    let mut command = Command::new(&program);
    command.args(&args).stdin(Stdio::piped());
    if program.rsplit('/').next() == Some("less") && std::env::var_os("LESS").is_none() {
        command.env("LESS", "FRX");
    }
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(_) => return Ok(false),
    };
    let write_result = match child.stdin.take() {
        Some(mut stdin) => stdin.write_all(text.as_bytes()),
        None => Ok(()),
    };
    let _ = child.wait();
    match write_result {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == ErrorKind::BrokenPipe => Ok(true),
        Err(error) => Err(format!("cannot write to pager: {error}")),
    }
}

fn pager_command() -> Option<(String, Vec<String>)> {
    let configured = std::env::var("REWEAVE_PAGER")
        .ok()
        .or_else(|| std::env::var("PAGER").ok());
    match configured {
        Some(value) if value.trim().is_empty() => None,
        Some(value) => {
            let mut parts = value.split_whitespace().map(str::to_owned);
            let program = parts.next()?;
            Some((program, parts.collect()))
        }
        None => Some(("less".into(), vec!["-R".into()])),
    }
}

pub(crate) fn color_enabled(choice: When) -> bool {
    match choice {
        When::Always => true,
        When::Never => false,
        When::Auto => {
            io::stdout().is_terminal()
                && std::env::var_os("NO_COLOR").is_none()
                && std::env::var_os("TERM").is_none_or(|term| term != "dumb")
        }
    }
}

pub(crate) fn terminal_output(text: &str, pager: When) -> Result<(), String> {
    let enabled = match pager {
        When::Always => true,
        When::Never => false,
        When::Auto => io::stdout().is_terminal(),
    };
    if enabled && page(text)? {
        return Ok(());
    }
    match io::stdout().lock().write_all(text.as_bytes()) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == ErrorKind::BrokenPipe => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}
