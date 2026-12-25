//! Project exact edits into contextual hunks and side-specific line numbers.

use std::ops::Range;

use anstyle::Style;

use super::*;
use crate::intraline;

pub(super) fn render_comparison(
    out: &mut String,
    diff: &RepositoryDiff,
    caches: &Caches,
    comparison: &SourceComparison,
    options: &TerminalOptions,
    write_files: bool,
) {
    let lines = display_lines(diff, caches, comparison);
    if !lines.iter().any(|line| line.changed) {
        return;
    }
    let boundary_chars = owner_boundary_chars(diff, comparison.owner);
    if comparison_owner_has_children(diff, comparison.owner)
        && display_lines_are_boundary_only(&lines, boundary_chars)
    {
        return;
    }

    let hunks = matches!(options.view, View::Hunks);
    if hunks && write_files {
        write_hunk_files(out, diff, comparison, options.color);
    }
    let ignored_tokens = owner_intraline_ignored_tokens(diff, comparison.owner);
    render_lines(out, &lines, options, ignored_tokens);
}

pub(super) fn render_lines(
    out: &mut String,
    lines: &[Display],
    options: &TerminalOptions,
    ignored_tokens: &[Box<str>],
) {
    let selected = context_ranges(lines, options.context);
    let hunks = options.view != View::Entity;
    let mut last_printed: Option<usize> = None;
    for (start, end) in selected {
        if let Some(previous) = last_printed {
            let omitted = start.saturating_sub(previous + 1);
            if omitted > 0 {
                let _ = writeln!(
                    out,
                    "       {}",
                    colored(
                        style::dim(),
                        format!(
                            "... {omitted} unchanged line{} ...",
                            if omitted == 1 { "" } else { "s" }
                        ),
                        options.color
                    )
                );
            }
        }
        if hunks {
            let mut old_start = hunk_start(lines, start, true);
            let mut new_start = hunk_start(lines, start, false);
            let old_count: u64 = lines[start..end].iter().map(|line| line.old_count).sum();
            let new_count: u64 = lines[start..end].iter().map(|line| line.new_count).sum();
            if old_count == 0 {
                old_start = new_start.saturating_sub(1);
            }
            if new_count == 0 {
                new_start = old_start.saturating_sub(1);
            }
            let (label, hunk_style) = hunk_kind(&lines[start..end]);
            let _ = writeln!(
                out,
                "  {}",
                colored(
                    hunk_style(),
                    format!("@@ -{old_start},{old_count} +{new_start},{new_count} @@ {label}"),
                    options.color
                )
            );
        }
        let emphasis = intraline_emphasis(&lines[start..end], ignored_tokens);
        for (relative, line) in lines[start..end].iter().enumerate() {
            let line_style = match line.prefix {
                '+' => style::added(),
                '-' => style::deleted(),
                '~' => style::label(),
                _ => style::dim(),
            };
            let display_number = if line.prefix == '~' {
                line.new_number.or(line.old_number)
            } else {
                line.old_number.or(line.new_number)
            };
            if options.view != View::Files || line.prefix == '~' {
                let _ = write!(out, "  ");
                style::start(out, style::dim(), options.color);
                let _ = write!(out, "{:>5}", display_number.unwrap_or(0));
                style::end(out, style::dim(), options.color);
                let _ = write!(out, " ");
            }
            if let Some(ranges) = emphasis[relative].as_deref() {
                let _ = write!(out, "{}", colored(line_style, line.prefix, options.color));
                let segment_style = if line.prefix == '+' {
                    style::added_segment()
                } else {
                    style::deleted_segment()
                };
                intraline::write_inline(out, &line.text, ranges, segment_style, options.color);
                let _ = writeln!(out);
            } else if line.prefix == ' ' {
                let _ = writeln!(
                    out,
                    "{}",
                    colored(style::dim(), format!(" {}", line.text), options.color)
                );
            } else {
                let _ = write!(out, "{}", colored(line_style, line.prefix, options.color));
                let text_style = match line.prefix {
                    '+' => style::added_segment(),
                    '-' => style::deleted_segment(),
                    _ => line_style,
                };
                style::start(out, text_style, options.color);
                let _ = write!(out, "{}", line.text);
                style::end(out, text_style, options.color);
                let _ = writeln!(out);
            }
        }
        last_printed = Some(end.saturating_sub(1));
    }
}

fn intraline_emphasis(
    lines: &[Display],
    ignored_tokens: &[Box<str>],
) -> Vec<Option<Vec<Range<usize>>>> {
    let mut emphasis = vec![None; lines.len()];
    let mut index = 0;
    while index < lines.len() {
        if lines[index].prefix != '-' {
            index += 1;
            continue;
        }
        let deleted_start = index;
        while index < lines.len() && lines[index].prefix == '-' {
            index += 1;
        }
        let deleted_end = index;
        let added_start = index;
        while index < lines.len() && lines[index].prefix == '+' {
            index += 1;
        }
        let added_end = index;
        let pairs = (deleted_end - deleted_start).min(added_end - added_start);
        for pair in 0..pairs {
            let (old_ranges, new_ranges) = intraline::changed_byte_ranges(
                &lines[deleted_start + pair].text,
                &lines[added_start + pair].text,
                ignored_tokens,
            );
            if old_ranges.is_empty() && new_ranges.is_empty() {
                continue;
            }
            emphasis[deleted_start + pair] = Some(old_ranges);
            emphasis[added_start + pair] = Some(new_ranges);
        }
    }
    emphasis
}

fn hunk_kind(lines: &[Display]) -> (&'static str, fn() -> Style) {
    let added = lines.iter().any(|line| line.prefix == '+');
    let deleted = lines.iter().any(|line| line.prefix == '-');
    let indentation = lines.iter().any(|line| line.prefix == '~');
    let kinds = u8::from(added) + u8::from(deleted) + u8::from(indentation);
    if kinds >= 2 {
        ("modified", style::modified_hunk as fn() -> Style)
    } else if added {
        ("added", style::added_hunk as fn() -> Style)
    } else if deleted {
        ("deleted", style::deleted_hunk as fn() -> Style)
    } else if indentation {
        ("indentation", style::modified_hunk as fn() -> Style)
    } else {
        ("unchanged", style::dim as fn() -> Style)
    }
}

fn write_hunk_files(
    out: &mut String,
    diff: &RepositoryDiff,
    comparison: &SourceComparison,
    color: bool,
) {
    let mut old_path = comparison
        .old_parts
        .first()
        .map(|span| diff.old.file(span.file).path.to_string())
        .unwrap_or_else(|| "/dev/null".into());
    let mut new_path = comparison
        .new_parts
        .first()
        .map(|span| diff.new.file(span.file).path.to_string())
        .unwrap_or_else(|| "/dev/null".into());
    match comparison.owner {
        ComparisonOwner::Match(id) => {
            if let Some(m) = diff.match_by_id(id) {
                old_path = diff.old.file(diff.old.file_of(m.old)).path.to_string();
                new_path = diff.new.file(diff.new.file_of(m.new)).path.to_string();
            }
        }
        ComparisonOwner::OldFileRoot(_) => new_path = "/dev/null".into(),
        ComparisonOwner::NewFileRoot(_) => old_path = "/dev/null".into(),
        _ => {
            if comparison.old_parts.is_empty() {
                old_path = new_path.clone();
            }
            if comparison.new_parts.is_empty() {
                new_path = old_path.clone();
            }
        }
    }
    let _ = writeln!(
        out,
        "  {}",
        colored(style::bold(), format!("--- {old_path}"), color)
    );
    let _ = writeln!(
        out,
        "  {}",
        colored(style::bold(), format!("+++ {new_path}"), color)
    );
}

fn hunk_start(lines: &[Display], start: usize, old: bool) -> u64 {
    let number = |line: &Display| {
        if old {
            line.old_number
        } else {
            line.new_number
        }
    };
    lines[start..]
        .iter()
        .find_map(number)
        .or_else(|| lines[..start].iter().rev().find_map(number))
        .unwrap_or(0)
}

fn context_ranges(lines: &[Display], context: usize) -> Vec<(usize, usize)> {
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        if !line.changed {
            continue;
        }
        let start = index.saturating_sub(context);
        let end = (index + context + 1).min(lines.len());
        match ranges.last_mut() {
            Some((_, previous_end)) if start <= *previous_end => {
                *previous_end = (*previous_end).max(end);
            }
            _ => ranges.push((start, end)),
        }
    }
    ranges
}
