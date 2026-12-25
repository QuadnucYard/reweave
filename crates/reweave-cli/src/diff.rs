//! Capture both endpoints once and select a projection of the global comparison.

use std::{fmt::Write, io};

use reweave_engine::{Engine, MatchOptions};
use reweave_report::{JsonOptions, TerminalOptions, View, terminal, write_json};

use crate::{
    args::{DiffArgs, Format, ViewArg},
    output::{color_enabled, terminal_output},
    providers::capture,
};

pub(crate) fn run(engine: &mut Engine, args: DiffArgs) -> Result<u8, (bool, String)> {
    match args.format {
        Format::Terminal if args.self_contained || args.pretty => {
            return Err((
                false,
                "--pretty and --self-contained require --format json".into(),
            ));
        }
        Format::Json if args.exclude_pure_moves || !args.path.is_empty() => {
            return Err((
                false,
                "--path and --exclude-pure-moves cannot filter canonical JSON".into(),
            ));
        }
        _ => {}
    }
    let [old, new] = capture(&args).map_err(|e| (false, e))?;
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
    let code = u8::from(args.exit_code && diff.has_changes());
    if args.format == Format::Json {
        let profile = engine.profile_id();
        let languages = engine.languages();
        let grammars = engine.grammars();
        let options = JsonOptions {
            old: &old,
            new: &new,
            profile: &profile,
            languages: &languages,
            grammars: &grammars,
            strict: args.strict,
            self_contained: args.self_contained,
            pretty: args.pretty,
        };
        write_json(&diff, &options, io::stdout().lock()).map_err(|e| (false, e.to_string()))?;
        return Ok(code);
    }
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
    Ok(code)
}
