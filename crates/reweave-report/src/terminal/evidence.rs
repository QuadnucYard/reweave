//! Explain alternative identities, diagnostics and search limits.

use reweave_model::Side;

use super::*;

pub(super) fn write_evidence(out: &mut String, diff: &RepositoryDiff, options: &TerminalOptions) {
    if options.explain {
        for candidate in &diff.alternatives {
            let a = diff.old.file(diff.old.file_of(candidate.old)).path.as_str();
            let b = diff.new.file(diff.new.file_of(candidate.new)).path.as_str();
            if options.visible(Some(a), Some(b)) {
                let _ = writeln!(
                    out,
                    "alternative: {a}#{} -> {b}#{} ({:.2}, {}, local endpoint margin {})",
                    candidate.old.0,
                    candidate.new.0,
                    candidate.score,
                    candidate.evidence.reason,
                    candidate
                        .evidence
                        .margin
                        .map_or_else(|| "unavailable".into(), |m| format!("{m:.3}"))
                );
            }
        }
    }

    let mut diagnostics: Vec<_> = diff
        .diagnostics
        .iter()
        .filter(|d| {
            options.explain || d.severity != Severity::Info || !d.message.starts_with("locked ")
        })
        .collect();
    diagnostics.sort_by_key(|d| match d.severity {
        Severity::Error => 0,
        Severity::Warning => 1,
        Severity::Info => 2,
    });
    let mut printed = false;
    for diagnostic in diagnostics {
        let location = if let (Some(side), Some(file)) = (diagnostic.side, diagnostic.file) {
            let forest = match side {
                Side::Old => &diff.old,
                Side::New => &diff.new,
            };
            let path = forest.file(file).path.as_str();
            if !options.visible(Some(path), None) {
                continue;
            }
            format!(
                " ({} {}:{})",
                side.as_str(),
                path,
                diagnostic.span.map_or(0, |span| span.start)
            )
        } else {
            String::new()
        };
        if !printed {
            let _ = writeln!(out, "\ndiagnostics:");
            printed = true;
        }
        let style = match diagnostic.severity {
            Severity::Error => style::error(),
            Severity::Warning => style::warning(),
            Severity::Info => style::dim(),
        };
        let _ = writeln!(
            out,
            "  {}",
            colored(
                style,
                format!(
                    "{:?}: {}{}",
                    diagnostic.severity, diagnostic.message, location
                ),
                options.color
            )
        );
    }
}
