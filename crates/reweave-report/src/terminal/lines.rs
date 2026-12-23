//! Convert exact spans into review lines with original side-specific coordinates.

use super::*;

pub(super) fn display_lines(
    diff: &RepositoryDiff,
    caches: &Caches,
    comparison: &SourceComparison,
) -> Vec<Display> {
    let mut lines = Vec::new();
    for edit in &comparison.edits {
        match edit {
            SourceEdit::Equal { old, new } => {
                push_equal_span(
                    &mut lines,
                    &diff.old.file(old.span.file).bytes,
                    &caches.old[old.span.file.0 as usize],
                    old.span.range,
                    &diff.new.file(new.span.file).bytes,
                    &caches.new[new.span.file.0 as usize],
                    new.span.range,
                );
            }
            SourceEdit::Delete { old } => {
                push_side_span(
                    &mut lines,
                    &diff.old.file(old.span.file).bytes,
                    &caches.old[old.span.file.0 as usize],
                    old.span.range,
                    '-',
                    true,
                );
            }
            SourceEdit::Insert { new } => {
                push_side_span(
                    &mut lines,
                    &diff.new.file(new.span.file).bytes,
                    &caches.new[new.span.file.0 as usize],
                    new.span.range,
                    '+',
                    false,
                );
            }
            SourceEdit::Indentation { old, new } => {
                let new_text = span_lines(&diff.new.file(new.span.file).bytes, new.span.range);
                let old_number =
                    line_number(&caches.old[old.span.file.0 as usize], old.span.range.start);
                let new_number =
                    line_number(&caches.new[new.span.file.0 as usize], new.span.range.start);
                for (offset, text) in (0..).zip(new_text) {
                    lines.push(Display {
                        prefix: '~',
                        old_number: Some(old_number + offset),
                        new_number: Some(new_number + offset),
                        old_count: 1,
                        new_count: 1,
                        text,
                        changed: true,
                    });
                }
            }
        }
    }
    lines
}

fn push_side_span(
    lines: &mut Vec<Display>,
    bytes: &[u8],
    starts: &[u64],
    range: ByteRange,
    prefix: char,
    old: bool,
) {
    for (number, text) in (line_number(starts, range.start)..).zip(span_lines(bytes, range)) {
        lines.push(Display {
            prefix,
            old_number: old.then_some(number),
            new_number: (!old).then_some(number),
            old_count: u64::from(old),
            new_count: u64::from(!old),
            text,
            changed: prefix != ' ',
        });
    }
}

fn push_equal_span(
    lines: &mut Vec<Display>,
    old_bytes: &[u8],
    old_starts: &[u64],
    old_range: ByteRange,
    new_bytes: &[u8],
    new_starts: &[u64],
    new_range: ByteRange,
) {
    let old_number = line_number(old_starts, old_range.start);
    let new_number = line_number(new_starts, new_range.start);
    let old_lines = span_lines(old_bytes, old_range);
    let new_lines = span_lines(new_bytes, new_range);
    debug_assert_eq!(old_lines.len(), new_lines.len());
    for (offset, text) in (0..).zip(old_lines) {
        lines.push(Display {
            prefix: ' ',
            old_number: Some(old_number + offset),
            new_number: Some(new_number + offset),
            old_count: 1,
            new_count: 1,
            text,
            changed: false,
        });
    }
}
