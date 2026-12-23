//! Group moves by destination and source module.

use reweave_model::{Distribution, EntityId};

use super::*;

pub(super) fn write_relocation_map(
    out: &mut String,
    diff: &RepositoryDiff,
    options: &TerminalOptions,
) {
    let mut destinations: BTreeMap<&str, BTreeMap<&str, Vec<&EntityChange>>> = BTreeMap::new();
    for change in &diff.changes {
        if !(change.properties.relocated || change.properties.inherited_relocation) {
            continue;
        }
        let (Some(old_path), Some(new_path)) =
            (change.old_path.as_deref(), change.new_path.as_deref())
        else {
            continue;
        };
        if !options.visible(Some(old_path), Some(new_path))
            || (options.exclude_pure_moves && change.is_pure_move())
        {
            continue;
        }
        destinations
            .entry(new_path)
            .or_default()
            .entry(old_path)
            .or_default()
            .push(change);
    }
    if !options.exclude_pure_moves {
        describe(out, "split", &diff.splits, &diff.old, &diff.new, options);
        describe(
            out,
            "consolidation",
            &diff.consolidations,
            &diff.new,
            &diff.old,
            options,
        );
    }
    if destinations.is_empty() {
        return;
    }

    let _ = writeln!(out, "\nrelocations:");
    for (destination, sources) in destinations {
        let _ = writeln!(
            out,
            "  {}",
            colored(style::bold(), destination, options.color)
        );
        for (source, mut items) in sources {
            items.sort_by_key(|change| change_title(diff, change));
            let _ = writeln!(
                out,
                "    {}",
                colored(
                    style::dim(),
                    format!(
                        "from {source} ({} item{})",
                        items.len(),
                        if items.len() == 1 { "" } else { "s" }
                    ),
                    options.color
                )
            );
            for change in items {
                let labels = property_labels(&change.properties);
                let suffix = if labels.is_empty() {
                    String::new()
                } else {
                    format!("  [{}]", labels.join(", "))
                };
                let _ = writeln!(out, "      {}{suffix}", change_title(diff, change));
                if let (Some(a), Some(b)) = (
                    change.old.and_then(|id| diff.old.parent(id)),
                    change.new.and_then(|id| diff.new.parent(id)),
                ) && let (Some(from), Some(to)) = (
                    locations::parent_label(&diff.old, a),
                    locations::parent_label(&diff.new, b),
                ) && from != to
                {
                    let _ = writeln!(out, "        owner: {from} -> {to}");
                }
            }
        }
    }
}

fn describe(
    out: &mut String,
    kind: &str,
    summaries: &[Distribution],
    source: &SourceForest,
    other: &SourceForest,
    options: &TerminalOptions,
) {
    for summary in summaries {
        let path = source.file(source.file_of(summary.parent)).path.as_str();
        let mut printed = false;
        for group in &summary.groups {
            let target = other.file(other.file_of(group.parent)).path.as_str();
            if !options.visible(Some(path), Some(target)) {
                continue;
            }
            if !printed {
                let _ = writeln!(
                    out,
                    "\n{kind} of continuing children in {}",
                    label(source, summary.parent)
                );
                printed = true;
            }
            let retained = if group.retained { " retained" } else { "" };
            let _ = writeln!(
                out,
                "  {}  {}/{}{retained}, {} tentative",
                label(other, group.parent),
                group.matches.len(),
                summary.total,
                group.tentative
            );
        }
    }
}

fn label(forest: &SourceForest, id: EntityId) -> String {
    let path = &forest.file(forest.file_of(id)).path;
    if forest.entity(id).is_root() {
        return path.to_string();
    }
    let name = locations::parent_label(forest, id).unwrap_or_default();
    format!("{path}::{name}#{}", id.0)
}
