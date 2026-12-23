//! Select and number declaration sections, keeping import blocks together.

use super::*;

pub(super) fn write_entities(
    out: &mut String,
    diff: &RepositoryDiff,
    caches: &Caches,
    options: &TerminalOptions,
) {
    let by_owner = group_comparisons(diff);
    let matched_descendant_old = matched_descendant_flags(diff, true);
    let matched_descendant_new = matched_descendant_flags(diff, false);
    let (displayed_indices, mut omitted) = visible_sections(diff, caches, options, &by_owner);
    let mut import_sections: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for &index in &displayed_indices {
        let change = &diff.changes[index];
        if change_is_import(diff, change) {
            let path = import_section_path(change);
            import_sections.entry(path).or_default().push(index);
        }
    }
    let total_sections = import_sections.len()
        + displayed_indices
            .iter()
            .filter(|&&index| !change_is_import(diff, &diff.changes[index]))
            .count();
    let mut rendered_import_sections = BTreeSet::new();
    let mut section_number = 0usize;
    let mut displayed_changes = 0usize;
    for &index in &displayed_indices {
        let change = &diff.changes[index];
        if change_is_import(diff, change) {
            let path = import_section_path(change);
            if !rendered_import_sections.insert(path.clone()) {
                continue;
            }
            section_number += 1;
            let indices = &import_sections[&path];
            displayed_changes += indices.len();
            render_import_section(
                out,
                diff,
                caches,
                &by_owner,
                indices,
                section_number,
                total_sections,
                options,
            );
            continue;
        }
        section_number += 1;
        displayed_changes += 1;
        let wrapper_only = change_is_container(diff, change)
            && (change.properties.deleted
                && change
                    .old
                    .is_some_and(|id| matched_descendant_old[id.0 as usize])
                || change.properties.added
                    && change
                        .new
                        .is_some_and(|id| matched_descendant_new[id.0 as usize]));
        write_heading(
            out,
            diff,
            change,
            options,
            wrapper_only,
            section_number,
            total_sections,
        );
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
    if displayed_changes == 0 {
        let _ = writeln!(out, "\nno entity changes");
    }

    omitted += render_residual(out, diff, caches, &by_owner, options);
    if omitted > 0 {
        let _ = writeln!(
            out,
            "{omitted} boundary or whitespace changes omitted (see --view files)"
        );
    }
}

fn visible_sections(
    diff: &RepositoryDiff,
    caches: &Caches,
    options: &TerminalOptions,
    by_owner: &BTreeMap<ComparisonOwner, Vec<&SourceComparison>>,
) -> (Vec<usize>, usize) {
    let mut omitted = 0;
    let mut displayed_indices = Vec::new();
    for (index, change) in diff.changes.iter().enumerate() {
        if !options.visible(change.old_path.as_deref(), change.new_path.as_deref()) {
            continue;
        }
        if options.exclude_pure_moves && change.is_pure_move() {
            continue;
        }
        let properties = change.properties;
        let interesting = properties.added
            || properties.deleted
            || properties.relocated
            || properties.inherited_relocation
            || properties.renamed
            || properties.reparented
            || properties.reordered
            || properties.modified;
        if !interesting {
            continue;
        }
        if !properties.relocated
            && !properties.inherited_relocation
            && !properties.reordered
            && !properties.reparented
            && !properties.renamed
            && matched_container_is_boundary_only(diff, caches, by_owner, change)
        {
            omitted += 1;
            continue;
        }
        displayed_indices.push(index);
    }
    (displayed_indices, omitted)
}

fn write_heading(
    out: &mut String,
    diff: &RepositoryDiff,
    change: &EntityChange,
    options: &TerminalOptions,
    wrapper_only: bool,
    section_number: usize,
    total_sections: usize,
) {
    let marker = if change.properties.added {
        '+'
    } else if change.properties.deleted {
        '-'
    } else {
        '~'
    };
    let title = change_title(diff, change);
    let mut labels = property_labels(&change.properties);
    if change
        .match_id
        .and_then(|id| diff.match_by_id(id))
        .is_some_and(|m| m.state == MatchState::Tentative)
    {
        labels.push("tentative");
    }
    let style = if change.properties.added {
        style::added()
    } else if change.properties.deleted {
        style::deleted()
    } else {
        style::changed()
    };
    let counter = format!("[{section_number}/{total_sections}]");
    let _ = writeln!(out);
    write_change_header(
        out,
        "",
        marker,
        style,
        &title,
        &labels,
        &counter,
        options.color,
    );
    write_locations(out, diff, change, options.color);
    if wrapper_only {
        let _ = writeln!(
            out,
            "  {}",
            colored(
                style::dim(),
                "[child declarations shown separately]",
                options.color
            )
        );
    }
    if options.explain
        && let Some(match_id) = change.match_id
        && let Some(entry) = diff.match_by_id(match_id)
    {
        let _ = writeln!(
            out,
            "  {}",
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
                        .map(|margin| format!(", local endpoint margin {margin:.3}"))
                        .unwrap_or_default()
                ),
                options.color
            )
        );
    }
}
