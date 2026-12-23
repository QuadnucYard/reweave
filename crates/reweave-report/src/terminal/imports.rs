//! Group changed import sources within one section per file.

use super::*;

pub(super) fn change_is_import(diff: &RepositoryDiff, change: &EntityChange) -> bool {
    change
        .new
        .map(|entity| diff.new.entity(entity).category)
        .or_else(|| change.old.map(|entity| diff.old.entity(entity).category))
        == Some(EntityCategory::Import)
}

pub(super) fn import_section_path(change: &EntityChange) -> String {
    change
        .new_path
        .clone()
        .or_else(|| change.old_path.clone())
        .unwrap_or_else(|| "<unknown>".into())
}

#[expect(
    clippy::too_many_arguments,
    reason = "section index and total are known only after filtering"
)]
pub(super) fn render_import_section(
    out: &mut String,
    diff: &RepositoryDiff,
    caches: &Caches,
    by_owner: &BTreeMap<ComparisonOwner, Vec<&SourceComparison>>,
    indices: &[usize],
    section_number: usize,
    total_sections: usize,
    options: &TerminalOptions,
) {
    let _ = writeln!(out);
    write_change_header(
        out,
        "",
        '~',
        style::changed(),
        "imports",
        &[],
        &format!("[{section_number}/{total_sections}]"),
        options.color,
    );
    let mut changes: Vec<&EntityChange> =
        indices.iter().map(|index| &diff.changes[*index]).collect();
    changes.sort_by_key(|change| {
        change
            .new
            .map(|entity| diff.new.entity(entity).extent.full.start)
            .or_else(|| {
                change
                    .old
                    .map(|entity| diff.old.entity(entity).extent.full.start)
            })
            .unwrap_or(u64::MAX)
    });
    let old_path = changes.iter().find_map(|change| change.old_path.as_deref());
    let new_path = changes.iter().find_map(|change| change.new_path.as_deref());
    let path_line = match (old_path, new_path) {
        (Some(old), Some(new)) if old != new => format!("{old} -> {new}"),
        (_, Some(new)) => new.to_owned(),
        (Some(old), None) => old.to_owned(),
        _ => String::new(),
    };
    if !path_line.is_empty() {
        let _ = writeln!(out, "  {}", colored(style::dim(), path_line, options.color));
    }
    let source_total = changes.len();
    for (source_index, change) in changes.into_iter().enumerate() {
        let marker = if change.properties.added {
            '+'
        } else if change.properties.deleted {
            '-'
        } else {
            '~'
        };
        let source = change
            .new_name
            .as_deref()
            .or(change.old_name.as_deref())
            .unwrap_or("imports");
        let labels = property_labels(&change.properties);
        let counter = format!("[source {}/{source_total}]", source_index + 1);
        let style = if change.properties.added {
            style::added()
        } else if change.properties.deleted {
            style::deleted()
        } else {
            style::changed()
        };
        write_change_header(
            out,
            "  ",
            marker,
            style,
            source,
            &labels,
            &counter,
            options.color,
        );
        if options.explain
            && let Some(match_id) = change.match_id
            && let Some(entry) = diff.match_by_id(match_id)
        {
            let _ = writeln!(
                out,
                "    {}",
                colored(
                    style::dim(),
                    format!(
                        "evidence: {} (score {:.2}, {:?}{})",
                        entry.evidence.reason,
                        entry.score,
                        entry.state,
                        entry
                            .evidence
                            .margin
                            .map(|margin| format!(", margin {margin:.3}"))
                            .unwrap_or_default()
                    ),
                    options.color
                )
            );
        }
        let owner = if let Some(match_id) = change.match_id {
            Some(ComparisonOwner::Match(match_id))
        } else if let Some(new) = change.new {
            Some(ComparisonOwner::AddedEntity(new))
        } else {
            change.old.map(ComparisonOwner::DeletedEntity)
        };
        if let Some(owner) = owner
            && let Some(comparisons) = by_owner.get(&owner)
        {
            for comparison in comparisons {
                render_comparison(out, diff, caches, comparison, options, true);
            }
        }
    }
}
