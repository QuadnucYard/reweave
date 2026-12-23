//! Group moves by destination and source module.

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
