//! Shared display helpers.

use reweave_model::{
    ByteRange, ChangeProperties, EntityChange, FileId, RepositoryDiff, SourceForest,
    forest::line_starts,
};

pub fn file_line_starts(forest: &SourceForest, file: FileId) -> Vec<u64> {
    line_starts(&forest.file(file).bytes)
}

pub fn line_number(starts: &[u64], offset: u64) -> u64 {
    let index = starts.partition_point(|start| *start <= offset);
    index.max(1) as u64
}

/// Splits a byte range into display lines, keeping original terminators out of
/// the displayed text but preserving all other bytes.
pub fn span_lines(bytes: &[u8], range: ByteRange) -> Vec<String> {
    if range.is_empty() {
        return Vec::new();
    }
    let slice = &bytes[range.as_usize()];
    let mut lines = Vec::new();
    let mut current = Vec::new();
    for byte in slice {
        if *byte == b'\n' {
            lines.push(String::from_utf8_lossy(&current).into_owned());
            current.clear();
        } else if *byte != b'\r' {
            current.push(*byte);
        }
    }
    if !current.is_empty() {
        lines.push(String::from_utf8_lossy(&current).into_owned());
    }
    lines
}

pub fn change_title(diff: &RepositoryDiff, change: &EntityChange) -> String {
    let name = change.new_name.as_deref().or(change.old_name.as_deref());
    let entity = change
        .new
        .map(|entity| diff.new.entity(entity))
        .or_else(|| change.old.map(|entity| diff.old.entity(entity)));
    let kind = entity
        .map(|entity| entity.category.as_str())
        .unwrap_or("entity");
    match name {
        Some(name) => format!("{kind} {name}"),
        None => {
            let detail = entity
                .map(|entity| {
                    entity
                        .owner
                        .as_deref()
                        .unwrap_or(entity.syntax_kind.as_ref())
                })
                .unwrap_or("anonymous");
            format!("{kind} {detail}")
        }
    }
}

pub fn property_labels(properties: &ChangeProperties) -> Vec<&'static str> {
    let mut labels = Vec::new();
    if properties.added {
        labels.push("added");
    }
    if properties.deleted {
        labels.push("deleted");
    }
    if properties.relocated {
        labels.push("moved");
    }
    if properties.inherited_relocation {
        labels.push("inherited move");
    }
    if properties.renamed {
        labels.push("renamed");
    }
    if properties.reparented {
        labels.push("reparented");
    }
    if properties.reordered {
        labels.push("reordered");
    }
    if properties.modified {
        labels.push("modified");
    }
    labels
}
