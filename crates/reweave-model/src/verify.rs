//! Mechanical verification of source ownership and layout invariants.

use std::{collections::BTreeSet, fmt};

use crate::{
    entity::SourcePart,
    forest::SourceForest,
    ids::{ByteRange, EntityId, FileId},
};

#[derive(Debug, Clone, PartialEq, Eq)]
/// Violation of a forest ownership invariant.
pub struct LayoutError {
    /// Affected file when available.
    pub file: Option<FileId>,
    /// Description of the inconsistency.
    pub message: String,
}

impl fmt::Display for LayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.file {
            Some(file) => write!(f, "file {file:?}: {}", self.message),
            None => f.write_str(&self.message),
        }
    }
}

fn error(file: Option<FileId>, message: impl Into<String>) -> LayoutError {
    LayoutError {
        file,
        message: message.into(),
    }
}

/// Checks bounds, laminarity, exclusive layout ownership, parent links,
/// fragment partitioning and exact reconstruction.
pub fn verify_forest(forest: &SourceForest) -> Vec<LayoutError> {
    let mut errors = Vec::new();

    if forest.entities().len() < forest.files().len() {
        errors.push(error(None, "fewer entities than files"));
        return errors;
    }

    for (index, file) in forest.files().iter().enumerate() {
        let fid = FileId(index as u32);
        let root = forest.root(fid);
        if root.0 as usize >= forest.entity_count() || !forest.entity(root).is_root() {
            return vec![error(Some(fid), "invalid file root")];
        }
        let len = file.len();
        let root_extent = forest.entity(root).extent;
        if root_extent.full != ByteRange::new(0, len) {
            errors.push(error(
                Some(fid),
                format!(
                    "root extent {:?} does not cover file length {len}",
                    root_extent.full
                ),
            ));
        }
    }

    let mut child_seen = vec![false; forest.entity_count()];
    for index in 0..forest.entities().len() {
        let id = EntityId(index as u32);
        let entity = forest.entity(id);
        let file = forest.file_of(id);
        let file_len = forest.file(file).len();

        let full = entity.extent.full;
        let core = entity.extent.core;
        if !entity.is_root() && (full.is_empty() || core.is_empty()) {
            errors.push(error(Some(file), format!("empty declaration {id:?}")));
        }
        if full.end > file_len || full.start > full.end || core.start > core.end {
            errors.push(error(
                Some(file),
                format!("entity {id:?} extent exceeds file length"),
            ));
        }
        if !full.contains_range(core) {
            errors.push(error(
                Some(file),
                format!("entity {id:?} core is not inside full extent"),
            ));
        }
        if let Some(header) = entity.extent.header
            && !core.contains_range(header)
        {
            errors.push(error(
                Some(file),
                format!("entity {id:?} header escapes core"),
            ));
        }
        if let Some(body) = entity.extent.body
            && !core.contains_range(body)
        {
            errors.push(error(
                Some(file),
                format!("entity {id:?} body escapes core"),
            ));
        }
        if let Some(name) = entity.name_span
            && !core.contains_range(name)
        {
            errors.push(error(
                Some(file),
                format!("entity {id:?} name escapes core"),
            ));
        }

        let mut cursor = full.start;
        let mut layout_children = BTreeSet::new();
        for part in &entity.layout {
            match part {
                SourcePart::Fragment(range) => {
                    if range.start >= range.end {
                        errors.push(error(
                            Some(file),
                            format!("entity {id:?} stores an empty fragment"),
                        ));
                    }
                    if range.start != cursor {
                        errors.push(error(
                            Some(file),
                            format!(
                                "entity {id:?} fragment starts at {} but layout cursor is {cursor}",
                                range.start
                            ),
                        ));
                    }
                    if range.end > full.end || range.start < full.start {
                        errors.push(error(
                            Some(file),
                            format!("entity {id:?} fragment escapes extent"),
                        ));
                    }
                    cursor = range.end;
                }
                SourcePart::Child(child) => {
                    if !layout_children.insert(*child) {
                        errors.push(error(
                            Some(file),
                            format!("entity {id:?} references child {child:?} twice"),
                        ));
                    }
                    if (child.0 as usize) >= forest.entity_count() {
                        errors.push(error(
                            Some(file),
                            format!("entity {id:?} has out-of-range child"),
                        ));
                        continue;
                    }
                    let child_entity = forest.entity(*child);
                    if forest.file_of(*child) != file {
                        errors.push(error(
                            Some(file),
                            format!("entity {id:?} has child from another file"),
                        ));
                    }
                    if child_entity.parent != Some(id) {
                        errors.push(error(
                            Some(file),
                            format!("entity {child:?} does not point back to parent {id:?}"),
                        ));
                    }
                    if child_entity.extent.full.start != cursor {
                        errors.push(error(
                            Some(file),
                            format!(
                                "child {child:?} starts at {} but layout cursor is {cursor}",
                                child_entity.extent.full.start
                            ),
                        ));
                    }
                    if !full.contains_range(child_entity.extent.full) {
                        errors.push(error(
                            Some(file),
                            format!("child {child:?} escapes parent extent"),
                        ));
                    }
                    let child_index = child.0 as usize;
                    if child_index < child_seen.len() {
                        if child_seen[child_index] {
                            errors.push(error(
                                Some(file),
                                format!("entity {child:?} is placed in more than one layout"),
                            ));
                        }
                        child_seen[child_index] = true;
                    }
                    cursor = child_entity.extent.full.end;
                }
            }
        }
        if cursor != full.end {
            errors.push(error(
                Some(file),
                format!(
                    "entity {id:?} layout ends at {cursor} but extent ends at {}",
                    full.end
                ),
            ));
        }

        let actual_children: BTreeSet<EntityId> = entity.children().collect();
        if actual_children != layout_children {
            errors.push(error(
                Some(file),
                format!("entity {id:?} child set disagrees with layout"),
            ));
        }
    }

    for (index, seen) in child_seen.iter().enumerate() {
        let entity = EntityId(index as u32);
        if forest.root(forest.file_of(entity)) == entity && forest.entity(entity).parent.is_none() {
            continue;
        }
        if !seen {
            let file = forest.file_of(entity);
            errors.push(error(
                Some(file),
                format!("entity {entity:?} is not placed in a layout"),
            ));
        }
    }

    errors.extend(verify_laminar(forest));
    errors.extend(verify_fragment_partition(forest));
    if !errors.is_empty() {
        return errors;
    }

    for (index, file) in forest.files().iter().enumerate() {
        let fid = FileId(index as u32);
        let reconstructed = forest.reconstruct(fid);
        if reconstructed != *file.bytes {
            errors.push(error(
                Some(fid),
                "recursive reconstruction does not reproduce original bytes",
            ));
        }
    }

    errors
}

fn verify_laminar(forest: &SourceForest) -> Vec<LayoutError> {
    let mut errors = Vec::new();
    let mut by_file: Vec<Vec<(ByteRange, EntityId)>> = vec![Vec::new(); forest.files().len()];
    for index in 0..forest.entity_count() {
        let id = EntityId(index as u32);
        let range = forest.entity(id).extent.full;
        if !range.is_empty() {
            by_file[forest.file_of(id).0 as usize].push((range, id));
        }
    }

    for (file_index, mut extents) in by_file.into_iter().enumerate() {
        let fid = FileId(file_index as u32);
        extents.sort_by(|(a, a_id), (b, b_id)| {
            a.start
                .cmp(&b.start)
                .then(b.end.cmp(&a.end))
                .then(a_id.cmp(b_id))
        });

        let mut stack: Vec<(ByteRange, EntityId)> = Vec::new();
        for (range, id) in extents {
            while let Some(&(top, _)) = stack.last() {
                if top.end <= range.start {
                    stack.pop();
                } else {
                    break;
                }
            }
            if let Some((top, top_id)) = stack.last() {
                if range.end > top.end {
                    errors.push(error(
                        Some(fid),
                        format!("entity {id:?} crosses entity {top_id:?}"),
                    ));
                    continue;
                }
                if range == *top && *top_id != forest.root(fid) {
                    errors.push(error(
                        Some(fid),
                        format!("entities {id:?} and {top_id:?} share an identical extent"),
                    ));
                    continue;
                }
            }
            stack.push((range, id));
        }
    }
    errors
}

fn verify_fragment_partition(forest: &SourceForest) -> Vec<LayoutError> {
    let mut errors = Vec::new();
    let mut by_file: Vec<Vec<ByteRange>> = vec![Vec::new(); forest.files().len()];
    for index in 0..forest.entity_count() {
        let entity = EntityId(index as u32);
        let file = forest.file_of(entity).0 as usize;
        by_file[file].extend(forest.owned_fragments(entity));
    }

    for (index, file) in forest.files().iter().enumerate() {
        let fid = FileId(index as u32);
        let mut fragments = std::mem::take(&mut by_file[index]);
        fragments.sort_by_key(|range| (range.start, range.end));

        let mut cursor = 0u64;
        for range in fragments {
            if range.start != cursor {
                errors.push(error(
                    Some(fid),
                    format!(
                        "owned fragments have a gap or overlap at {cursor}..{}",
                        range.start
                    ),
                ));
                cursor = range.end;
                continue;
            }
            cursor = range.end;
        }
        if cursor != file.len() {
            errors.push(error(
                Some(fid),
                format!(
                    "owned fragments end at {cursor}, file length is {}",
                    file.len()
                ),
            ));
        }
    }
    errors
}
