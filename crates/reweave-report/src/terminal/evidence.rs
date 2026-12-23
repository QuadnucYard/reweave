//! Explain alternative identities, diagnostics and search limits.

use super::*;

pub(super) fn write_evidence(out: &mut String, diff: &RepositoryDiff, options: &TerminalOptions) {
    if options.explain {
        for candidate in &diff.alternatives {
            let a = diff.old.file(diff.old.file_of(candidate.old)).path.as_str();
            let b = diff.new.file(diff.new.file_of(candidate.new)).path.as_str();
            if options.visible(Some(a), Some(b)) {
                let _ = writeln!(
                    out,
                    "alternative: {a}#{} -> {b}#{} ({:.2}, {}, local margin {:?})",
                    candidate.old.0,
                    candidate.new.0,
                    candidate.score,
                    candidate.evidence.reason,
                    candidate.evidence.margin
                );
            }
        }
    }

    let mut diagnostics: Vec<(usize, &Diagnostic)> = diff
        .diagnostics
        .iter()
        .enumerate()
        .filter(|(_, diagnostic)| {
            options.explain
                || diagnostic.severity != Severity::Info
                || !diagnostic.message.starts_with("locked ")
        })
        .collect();
    diagnostics.sort_by_key(|(_, diagnostic)| format!("{:?}", diagnostic.severity));
    if !diagnostics.is_empty() {
        let _ = writeln!(out, "\ndiagnostics:");
        for (index, diagnostic) in diagnostics {
            let forest = if index >= diff.old.diagnostics().len()
                && index < diff.old.diagnostics().len() + diff.new.diagnostics().len()
            {
                &diff.new
            } else {
                &diff.old
            };
            let location = diagnostic
                .file
                .and_then(|file| forest.files().get(file.0 as usize))
                .map(|file| {
                    format!(
                        " ({}:{})",
                        file.path,
                        diagnostic.span.map_or(0, |span| span.start)
                    )
                })
                .unwrap_or_default();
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
}
