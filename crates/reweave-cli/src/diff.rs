//! Capture both endpoints once and select a projection of the global comparison.

use std::fmt::Write;

use reweave_engine::{Engine, MatchOptions};
use reweave_report::{TerminalOptions, View, terminal};

use crate::{
    args::{DiffArgs, ViewArg},
    output::{color_enabled, terminal_output},
};

pub(crate) fn run(engine: &mut Engine, args: DiffArgs) -> Result<u8, (bool, String)> {
    let old = args.capture.read(&args.from).map_err(|e| (false, e))?;
    let new = args.capture.read(&args.to).map_err(|e| (false, e))?;
    let policy = MatchOptions {
        strict: args.strict,
        ..Default::default()
    };
    let diff = if args.no_verify {
        engine.compare_unverified(&old, &new, &policy)
    } else {
        engine
            .compare(&old, &new, &policy)
            .map_err(|e| (true, e.to_string()))?
            .into_inner()
    };
    let options = TerminalOptions {
        view: match args.view {
            ViewArg::Entity => View::Entity,
            ViewArg::Hunks => View::Hunks,
            ViewArg::Files => View::Files,
        },
        paths: args.path,
        stats: args.stat,
        relocations: args.relocations,
        comment_loss: args.comment_loss,
        explain: args.explain_matches,
        color: color_enabled(args.color),
        exclude_pure_moves: args.exclude_pure_moves,
        ..Default::default()
    };
    let mut text = String::new();
    for (side, snapshot) in [("from", old), ("to", new)] {
        let _ = writeln!(
            text,
            "{side} {}  scope {:?}",
            snapshot.label(),
            snapshot.scope().rules
        );
        for path in &snapshot.scope().excluded {
            let _ = writeln!(text, "  excluded {path}");
        }
    }
    text.push_str(&terminal(&diff, &options));
    terminal_output(&text, args.pager).map_err(|e| (false, e))?;
    Ok(u8::from(args.exit_code && diff.has_changes()))
}
