//! Format headings and independent placement changes.

use anstyle::Style;
use reweave_model::EntityId;

use super::*;

#[expect(clippy::too_many_arguments, reason = "shared change header formatting")]
pub(super) fn write_change_header(
    out: &mut String,
    indent: &str,
    marker: char,
    marker_style: Style,
    title: &str,
    labels: &[&str],
    counter: &str,
    color: bool,
) {
    let _ = write!(out, "{indent}");
    let _ = write!(out, "{}", colored(marker_style, marker, color));
    let _ = write!(out, " ");
    let _ = write!(out, "{}", colored(style::bold(), title, color));
    if !labels.is_empty() {
        let _ = write!(
            out,
            "  {}",
            colored(style::dim(), format!("[{}]", labels.join(", ")), color)
        );
    }
    let _ = writeln!(out, "  {}", colored(style::dim(), counter, color));
}

pub(super) fn parent_label(forest: &SourceForest, entity: EntityId) -> Option<String> {
    let entity = forest.entity(entity);
    entity
        .name
        .as_deref()
        .or(entity.owner.as_deref())
        .map(str::to_owned)
        .or_else(|| Some(entity.syntax_kind.to_string()))
}

pub(super) fn write_locations(
    out: &mut String,
    diff: &RepositoryDiff,
    change: &EntityChange,
    color: bool,
) {
    if let Some(id) = change.possible_copy_of {
        let path = &diff.old.file(diff.old.file_of(id)).path;
        let _ = writeln!(out, "  possible copy of {path}#{}", id.0);
    }
    match (&change.old_path, &change.new_path) {
        (Some(old), Some(new)) if old != new => {
            let _ = writeln!(
                out,
                "  {}",
                colored(style::dim(), format!("{old} -> {new}"), color)
            );
        }
        (Some(path), _) | (_, Some(path)) => {
            let _ = writeln!(out, "  {}", colored(style::dim(), path, color));
        }
        _ => {}
    }
    if let (Some(old_name), Some(new_name)) = (&change.old_name, &change.new_name)
        && old_name != new_name
    {
        let _ = writeln!(
            out,
            "  {}",
            colored(style::label(), format!("{old_name} -> {new_name}"), color)
        );
    }
    if change.properties.reordered
        && let (Some(old), Some(new)) = (change.old_ordinal, change.new_ordinal)
    {
        let _ = writeln!(
            out,
            "  {}",
            colored(style::label(), format!("order {old} -> {new}"), color)
        );
    }
    if change.properties.reparented {
        let old_parent = change.old.and_then(|entity| diff.old.parent(entity));
        let new_parent = change.new.and_then(|entity| diff.new.parent(entity));
        if let (Some(old), Some(new)) = (
            old_parent.and_then(|entity| parent_label(&diff.old, entity)),
            new_parent.and_then(|entity| parent_label(&diff.new, entity)),
        ) && old != new
        {
            let _ = writeln!(
                out,
                "  {}",
                colored(style::dim(), format!("owner: {old} -> {new}"), color)
            );
        }
    }
}
