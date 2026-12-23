//! Count unique physical lines touched by exact source edits.

use reweave_model::{ChangeProperties, SourceSpan};

use super::*;
pub(super) fn write_entity_stats(
    out: &mut String,
    diff: &RepositoryDiff,
    caches: &Caches,
    color: bool,
) {
    let mut deleted_bytes = 0u64;
    let mut added_bytes = 0u64;
    let mut deleted = BTreeSet::new();
    let mut added = BTreeSet::new();
    let mut indentation = BTreeSet::new();
    let touch = |lines: &mut BTreeSet<_>, starts: &[Vec<u64>], span: SourceSpan| {
        let starts = &starts[span.file.0 as usize];
        for n in line_number(starts, span.range.start)..=line_number(starts, span.range.end - 1) {
            lines.insert((span.file, n));
        }
    };
    for edit in diff.comparisons.iter().flat_map(|c| &c.edits) {
        match edit {
            SourceEdit::Delete { old } => {
                deleted_bytes += old.span.range.len();
                touch(&mut deleted, &caches.old, old.span);
            }
            SourceEdit::Insert { new } => {
                added_bytes += new.span.range.len();
                touch(&mut added, &caches.new, new.span);
            }
            SourceEdit::Indentation { old, new } => {
                deleted_bytes += old.span.range.len();
                added_bytes += new.span.range.len();
                touch(&mut indentation, &caches.old, old.span);
            }
            SourceEdit::Equal { .. } => {}
        }
    }
    let deleted_lines = deleted.len();
    let added_lines = added.len();
    let indentation_lines = indentation.difference(&deleted).count();
    let count = |predicate: fn(&ChangeProperties) -> bool| {
        diff.changes
            .iter()
            .filter(|change| predicate(&change.properties))
            .count()
    };
    let _ = writeln!(
        out,
        "\n{}",
        colored(style::bold(), "statistics (entity-aligned):", color)
    );
    let _ = write!(out, "  ");
    style::start(out, style::added(), color);
    let _ = write!(out, "+{added_lines}");
    style::end(out, style::added(), color);
    let _ = write!(out, " ");
    style::start(out, style::deleted(), color);
    let _ = write!(out, "-{deleted_lines}");
    style::end(out, style::deleted(), color);
    let _ = write!(out, " lines, ");
    style::start(out, style::added(), color);
    let _ = write!(out, "+{added_bytes}");
    style::end(out, style::added(), color);
    let _ = write!(out, " ");
    style::start(out, style::deleted(), color);
    let _ = write!(out, "-{deleted_bytes}");
    style::end(out, style::deleted(), color);
    let _ = writeln!(out, " bytes");
    if indentation_lines > 0 {
        let _ = writeln!(
            out,
            "  {}",
            colored(
                style::label(),
                format!("~{indentation_lines} indentation-only lines (excluded from +/-)"),
                color
            )
        );
    }
    let _ = writeln!(
        out,
        "  moved {}, inherited moves {}, renamed {}, reparented {}, reordered {}, added {}, deleted {}",
        count(|properties| properties.relocated),
        count(|properties| properties.inherited_relocation),
        count(|properties| properties.renamed),
        count(|properties| properties.reparented),
        count(|properties| properties.reordered),
        count(|properties| properties.added),
        count(|properties| properties.deleted),
    );
}
