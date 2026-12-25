//! Group adjacent imports from the same source.

use reweave_model::{ByteRange, EntityCategory};

use super::query::Candidate;
use crate::profile::ImportSourceKind;

/// Consecutive import declarations are presented as one entity. Per-statement
/// import changes are mostly noise: the useful review unit is the import block.
/// Only imports separated by whitespace are merged; comments, code, or nested
/// declarations begin a new group.
fn import_source(bytes: &[u8], core: ByteRange, kind: ImportSourceKind) -> Option<Box<str>> {
    let text = &bytes[core.as_usize()];
    match kind {
        ImportSourceKind::None => None,
        ImportSourceKind::RustUse => rust_import_source(text),
        ImportSourceKind::Quoted => quoted_source(text),
        ImportSourceKind::PythonModule => python_import_source(text),
    }
}

/// Extracts the first path segment of a `use` declaration. Imports such as
/// `use std::{fmt, io};` and `use std::path::Path;` share the source `std`.
fn rust_import_source(text: &[u8]) -> Option<Box<str>> {
    let mut index = 0;
    while index < text.len() {
        let starts_use = text[index..].starts_with(b"use")
            && text
                .get(index + 3)
                .is_none_or(|byte| !byte.is_ascii_alphanumeric() && *byte != b'_');
        if starts_use {
            index += 3;
            break;
        }
        index += 1;
    }
    if index >= text.len() && !text.ends_with(b"use") {
        return None;
    }
    while text.get(index).is_some_and(u8::is_ascii_whitespace) {
        index += 1;
    }
    while text.get(index..index + 2) == Some(b"::") {
        index += 2;
    }
    let start = index;
    while text
        .get(index)
        .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
    {
        index += 1;
    }
    (index > start).then(|| {
        String::from_utf8_lossy(&text[start..index])
            .into_owned()
            .into_boxed_str()
    })
}

/// Extracts the top-level module from Python `import` and `from ... import`
/// statements, preserving leading dots on relative imports.
fn python_import_source(text: &[u8]) -> Option<Box<str>> {
    let trimmed = text.trim_ascii_start();
    let rest = if let Some(after_from) = strip_keyword(trimmed, b"from") {
        after_from
    } else {
        strip_keyword(trimmed, b"import")?
    };
    let rest = rest.trim_ascii_start();
    let dots = rest.iter().take_while(|byte| **byte == b'.').count();
    let ident_end = rest[dots..]
        .iter()
        .position(|byte| !byte.is_ascii_alphanumeric() && *byte != b'_')
        .map_or(rest.len(), |offset| dots + offset);
    (ident_end > 0).then(|| {
        String::from_utf8_lossy(&rest[..ident_end])
            .into_owned()
            .into_boxed_str()
    })
}

fn strip_keyword<'a>(text: &'a [u8], keyword: &[u8]) -> Option<&'a [u8]> {
    let rest = text.strip_prefix(keyword)?;
    rest.first()
        .is_some_and(|byte| byte.is_ascii_whitespace() || *byte == b'.')
        .then_some(rest)
}

fn quoted_source(text: &[u8]) -> Option<Box<str>> {
    let quote_pos = text.iter().position(|byte| matches!(byte, b'"' | b'\''))?;
    let quote = text[quote_pos];
    let after = &text[quote_pos + 1..];
    let end = after.iter().position(|byte| *byte == quote)?;
    (end > 0).then(|| {
        String::from_utf8_lossy(&after[..end])
            .into_owned()
            .into_boxed_str()
    })
}

fn include_line_ending(end: u64, bytes: &[u8]) -> u64 {
    match bytes.get(end as usize..end as usize + 2) {
        Some([b'\r', b'\n']) => end + 2,
        _ if bytes.get(end as usize) == Some(&b'\n') => end + 1,
        _ => end,
    }
}

pub(super) fn group_consecutive_imports(
    mut candidates: Vec<Candidate>,
    bytes: &[u8],
    source_kind: ImportSourceKind,
) -> Vec<Candidate> {
    let mut grouped = Vec::with_capacity(candidates.len());
    let mut pending: Option<(Candidate, Option<Box<str>>)> = None;
    for mut candidate in candidates.drain(..) {
        let original_kind = (candidate.category == EntityCategory::Import).then(|| {
            let kind = candidate.syntax_kind.clone();
            // Imports from the same source and syntax kind form one review
            // item. A single import is still a one-statement group. Body
            // features over the whole group make import-only edits matchable.
            // Include the terminating newline so adding another import does
            // not turn the previous last line into a replacement.
            candidate.name = import_source(bytes, candidate.core, source_kind);
            candidate.name_span = None;
            candidate.core.end = include_line_ending(candidate.core.end, bytes);
            candidate.full.end = include_line_ending(candidate.full.end, bytes);
            candidate.syntax_kind = "imports".into();
            candidate.body = Some(candidate.core);
            kind
        });
        if let Some((current, current_kind)) = pending.as_mut() {
            let adjacent_imports = current.category == EntityCategory::Import
                && candidate.category == EntityCategory::Import
                && *current_kind == original_kind
                && current.name == candidate.name
                && current.full.end <= candidate.full.start
                && bytes[current.full.end as usize..candidate.full.start as usize]
                    .iter()
                    .all(u8::is_ascii_whitespace);
            if adjacent_imports {
                current.core.end = candidate.core.end.max(current.core.end);
                current.full.end = candidate.full.end.max(current.full.end);
                current.body = Some(current.core);
                continue;
            }
            grouped.push(pending.take().expect("pending candidate exists").0);
        }
        pending = Some((candidate, original_kind));
    }
    if let Some((last, _)) = pending {
        grouped.push(last);
    }
    grouped
}
