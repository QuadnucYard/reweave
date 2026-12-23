//! Show changes in source outside declarations.

use super::*;

pub(super) fn render_residual(
    out: &mut String,
    diff: &RepositoryDiff,
    caches: &Caches,
    by_owner: &BTreeMap<ComparisonOwner, Vec<&SourceComparison>>,
    options: &TerminalOptions,
) -> usize {
    let mut omitted = 0;
    let mut residual: Vec<(&ComparisonOwner, &Vec<&SourceComparison>)> = by_owner
        .iter()
        .filter(|(owner, _)| {
            matches!(
                owner,
                ComparisonOwner::Root(_)
                    | ComparisonOwner::OldFileRoot(_)
                    | ComparisonOwner::NewFileRoot(_)
            )
        })
        .collect();
    residual.sort_by_key(|(owner, _)| match owner {
        ComparisonOwner::Root(file)
        | ComparisonOwner::OldFileRoot(file)
        | ComparisonOwner::NewFileRoot(file) => file.0,
        _ => u32::MAX,
    });

    let mut printed_header = false;
    for (owner, comparisons) in residual {
        let paths = match *owner {
            ComparisonOwner::Root(id) => (
                Some(diff.old.file(id).path.as_str()),
                diff.root_matches
                    .get(&id)
                    .map(|&n| diff.new.file(n).path.as_str()),
            ),
            ComparisonOwner::OldFileRoot(id) => (Some(diff.old.file(id).path.as_str()), None),
            ComparisonOwner::NewFileRoot(id) => (None, Some(diff.new.file(id).path.as_str())),
            _ => continue,
        };
        if !options.visible(paths.0, paths.1) {
            continue;
        }
        if comparisons.iter().any(|unit| {
            unit.old_parts
                .iter()
                .any(|span| !diff.old.file(span.file).is_text())
                || unit
                    .new_parts
                    .iter()
                    .any(|span| !diff.new.file(span.file).is_text())
        }) {
            continue;
        }
        let meaningful: Vec<&SourceComparison> = comparisons
            .iter()
            .copied()
            .filter(|comparison| !comparison_is_boundary_only(diff, caches, comparison))
            .collect();
        if meaningful.is_empty() {
            if comparisons
                .iter()
                .flat_map(|c| &c.edits)
                .any(|e| !matches!(e, SourceEdit::Equal { .. }))
            {
                omitted += 1;
            }
            continue;
        }
        if !printed_header {
            let _ = writeln!(
                out,
                "\n{}",
                colored(
                    style::bold(),
                    "residual source (file wrappers, imports, unattached code):",
                    options.color
                )
            );
            printed_header = true;
        }
        match owner {
            ComparisonOwner::Root(old_file) => {
                if let Some(new_file) = diff.root_matches.get(old_file) {
                    let _ = writeln!(
                        out,
                        "\n{}",
                        colored(
                            style::changed(),
                            format!(
                                "~ file {} -> {}",
                                diff.old.file(*old_file).path,
                                diff.new.file(*new_file).path
                            ),
                            options.color
                        )
                    );
                }
            }
            ComparisonOwner::OldFileRoot(file) => {
                let _ = writeln!(
                    out,
                    "\n{}",
                    colored(
                        style::deleted(),
                        format!("- file {}", diff.old.file(*file).path),
                        options.color
                    )
                );
            }
            ComparisonOwner::NewFileRoot(file) => {
                let _ = writeln!(
                    out,
                    "\n{}",
                    colored(
                        style::added(),
                        format!("+ file {}", diff.new.file(*file).path),
                        options.color
                    )
                );
            }
            _ => {}
        }
        for comparison in meaningful {
            render_comparison(out, diff, caches, comparison, options, true);
        }
    }
    omitted
}
