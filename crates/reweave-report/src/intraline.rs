//! Character-level change ranges for paired replacement lines.

use std::{fmt::Write, ops::Range};

use anstyle::Style;
use imara_diff::{Algorithm, Diff, InternedInput, TokenSource};

use crate::style;

const MAX_INTRALINE_CHARS: usize = 4096;

struct WordSource<'a>(&'a str);

struct WordIter<'a> {
    text: &'a str,
    offset: usize,
}

impl<'a> Iterator for WordIter<'a> {
    type Item = &'a str;

    fn next(&mut self) -> Option<Self::Item> {
        let (start, end) = next_token(self.text, self.offset)?;
        self.offset = end;
        Some(&self.text[start..end])
    }
}

impl<'a> TokenSource for WordSource<'a> {
    type Token = &'a str;
    type Tokenizer = WordIter<'a>;

    fn tokenize(&self) -> Self::Tokenizer {
        WordIter {
            text: self.0,
            offset: 0,
        }
    }

    fn estimate_tokens(&self) -> u32 {
        token_spans(self.0).len() as u32
    }
}

fn next_token(text: &str, offset: usize) -> Option<(usize, usize)> {
    if offset >= text.len() {
        return None;
    }
    let rest = &text[offset..];
    let first = rest.chars().next()?;
    let class = token_class(first);
    let mut end = offset + first.len_utf8();
    if class != 2 {
        for (relative, ch) in rest[first.len_utf8()..].char_indices() {
            if token_class(ch) != class {
                break;
            }
            end = offset + first.len_utf8() + relative + ch.len_utf8();
        }
    }
    Some((offset, end))
}

fn token_class(ch: char) -> u8 {
    if ch.is_alphanumeric() || ch == '_' {
        0
    } else if ch.is_whitespace() {
        1
    } else {
        2
    }
}

fn token_spans(text: &str) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut offset = 0;
    while let Some((start, end)) = next_token(text, offset) {
        spans.push((start, end));
        offset = end;
    }
    spans
}

/// Returns byte ranges that differ between two same-line strings.
/// Empty ranges on one side represent a pure insertion or deletion.
/// Tokenization keeps identifiers and numeric literals intact.
pub(crate) fn changed_byte_ranges(
    old: &str,
    new: &str,
    ignored_tokens: &[Box<str>],
) -> (Vec<Range<usize>>, Vec<Range<usize>>) {
    if old.chars().count() + new.chars().count() > MAX_INTRALINE_CHARS {
        return (whole_range(old), whole_range(new));
    }
    let old_spans = token_spans(old);
    let new_spans = token_spans(new);
    let input = InternedInput::new(WordSource(old), WordSource(new));
    let diff = Diff::compute(Algorithm::Myers, &input);
    let mut old_ranges = Vec::new();
    let mut new_ranges = Vec::new();
    for hunk in diff.hunks() {
        push_token_range(
            &mut old_ranges,
            &old_spans,
            old,
            hunk.before,
            ignored_tokens,
        );
        push_token_range(&mut new_ranges, &new_spans, new, hunk.after, ignored_tokens);
    }
    (old_ranges, new_ranges)
}

fn push_token_range(
    ranges: &mut Vec<Range<usize>>,
    spans: &[(usize, usize)],
    text: &str,
    token_range: Range<u32>,
    ignored_tokens: &[Box<str>],
) {
    for index in token_range {
        let (start, end) = spans[index as usize];
        let token = &text[start..end];
        if ignored_tokens
            .iter()
            .any(|ignored| ignored.as_ref() == token)
        {
            continue;
        }
        push_range(ranges, start, end);
    }
}

fn whole_range(text: &str) -> Vec<Range<usize>> {
    if text.is_empty() {
        Vec::new()
    } else {
        std::iter::once(0..text.len()).collect()
    }
}

fn push_range(ranges: &mut Vec<Range<usize>>, start: usize, end: usize) {
    if start >= end {
        return;
    }
    if let Some(previous) = ranges.last_mut()
        && previous.end == start
    {
        previous.end = end;
        return;
    }
    ranges.push(start..end);
}

pub(crate) fn write_inline(
    out: &mut String,
    text: &str,
    ranges: &[Range<usize>],
    segment_style: Style,
    color: bool,
) {
    let mut cursor = 0;
    for range in ranges {
        if range.start > cursor {
            let _ = write!(out, "{}", &text[cursor..range.start]);
        }
        style::start(out, segment_style, color);
        let _ = write!(out, "{}", &text[range.start..range.end]);
        style::end(out, segment_style, color);
        cursor = range.end;
    }
    if cursor < text.len() {
        let _ = write!(out, "{}", &text[cursor..]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pure_insertion_highlights_only_the_inserted_text() {
        let (old, new) = changed_byte_ranges("f(1)", "f(1, 2)", &[]);
        assert!(old.is_empty(), "{old:?}");
        assert_eq!(new, vec![3..6], "{new:?}");
        assert_eq!(&"f(1, 2)"[new[0].clone()], ", 2");
    }

    #[test]
    fn words_are_not_split_by_the_diff() {
        let (old, new) = changed_byte_ranges("s1", "changed1", &[]);
        assert_eq!(old, vec![0..2], "{old:?}");
        assert_eq!(new, vec![0..8], "{new:?}");
    }

    #[test]
    fn configured_boundary_tokens_do_not_become_intraline_changes() {
        let ignored: Vec<Box<str>> = vec!["{".into(), "}".into()];
        let (old, new) =
            changed_byte_ranges("use x::{Type, TypeView};", "use x::TypeView;", &ignored);
        assert!(new.is_empty(), "{new:?}");
        let changed: String = old
            .iter()
            .map(|range| &"use x::{Type, TypeView};"[range.clone()])
            .collect();
        assert!(changed.contains("Type"), "{changed:?}");
        for delimiter in ["{", "}", "::", ";"] {
            assert!(!changed.contains(delimiter), "{delimiter:?} in {changed:?}");
        }

        let (old_unignored, new_unignored) = changed_byte_ranges("a = {1}", "a = 1", &[]);
        assert!(new_unignored.is_empty(), "{new_unignored:?}");
        let kept: Vec<&str> = old_unignored
            .iter()
            .map(|range| &"a = {1}"[range.clone()])
            .collect();
        assert_eq!(kept, vec!["{", "}"]);
    }

    #[test]
    fn visibility_parentheses_stay_in_the_changed_range() {
        let old = "    pub(crate) association_applies: Option<bool>";
        let new = "    pub association_applies: Option<bool>";
        let (old_ranges, new_ranges) = changed_byte_ranges(old, new, &[]);
        assert!(new_ranges.is_empty(), "{new_ranges:?}");
        let changed: String = old_ranges.iter().map(|range| &old[range.clone()]).collect();
        assert_eq!(changed, "(crate)", "{old_ranges:?}");
    }

    #[test]
    fn unicode_changes_stay_on_character_boundaries() {
        let (old, new) = changed_byte_ranges("é1", "é1, 2", &[]);
        assert!(old.is_empty(), "{old:?}");
        assert_eq!(&"é1, 2"[new[0].clone()], ", 2");
    }
}
