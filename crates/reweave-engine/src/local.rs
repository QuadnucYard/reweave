//! Lossless local comparisons over directly owned source layouts.
//!
//! Container gaps are segmented by child boundaries, aligned structurally,
//! and then compared line-by-line. No synthetic bytes are ever inserted into
//! the canonical edit stream.

mod gaps;
mod lines;
use std::collections::{BTreeMap, BTreeSet};

use gaps::compare_gaps;
use lines::diff_spans;
use reweave_model::{
    ByteRange, ComparisonId, ComparisonOwner, Diagnostic, EntityId, EntityMatch, FileId, MatchId,
    Side, SourceComparison, SourceEdit, SourceForest, SourceRef, SourceSpan,
};

#[derive(Debug, Default)]
pub struct LocalResult {
    pub comparisons: Vec<SourceComparison>,
    pub modified: BTreeMap<MatchId, bool>,
    pub diagnostics: Vec<Diagnostic>,
}

#[derive(Debug)]
struct Unit {
    owner: ComparisonOwner,
    old_parts: Vec<SourceSpan>,
    new_parts: Vec<SourceSpan>,
    edits: Vec<SourceEdit>,
}

pub fn compare(
    old: &SourceForest,
    new: &SourceForest,
    matches: &[EntityMatch],
    root_matches: &BTreeMap<FileId, FileId>,
) -> LocalResult {
    let old_to_match: BTreeMap<EntityId, &EntityMatch> =
        matches.iter().map(|entry| (entry.old, entry)).collect();
    let new_matched: BTreeSet<EntityId> = matches.iter().map(|entry| entry.new).collect();

    let mut units: Vec<Unit> = Vec::new();
    let mut modified: BTreeMap<MatchId, bool> = BTreeMap::new();
    let mut bounded_alignments = 0usize;

    // Matched file roots.
    for (old_file, new_file) in root_matches {
        let old_root = old.root(*old_file);
        let new_root = new.root(*new_file);
        compare_gaps(
            old,
            new,
            old_root,
            new_root,
            ComparisonOwner::Root(*old_file),
            &old_to_match,
            &[],
            &[],
            &mut units,
            &mut modified,
            &mut bounded_alignments,
        );
    }

    // Unmatched old file roots.
    for (index, _) in old.files().iter().enumerate() {
        let file = FileId(index as u32);
        if root_matches.contains_key(&file) {
            continue;
        }
        let root = old.root(file);
        for fragment in old.owned_fragments(root) {
            units.push(Unit {
                owner: ComparisonOwner::OldFileRoot(file),
                old_parts: vec![SourceSpan::new(file, fragment)],
                new_parts: Vec::new(),
                edits: vec![SourceEdit::Delete {
                    old: SourceRef::new(Side::Old, SourceSpan::new(file, fragment)),
                }],
            });
        }
    }
    for (index, _) in new.files().iter().enumerate() {
        let file = FileId(index as u32);
        if root_matches.values().any(|mapped| *mapped == file) {
            continue;
        }
        let root = new.root(file);
        for fragment in new.owned_fragments(root) {
            units.push(Unit {
                owner: ComparisonOwner::NewFileRoot(file),
                old_parts: Vec::new(),
                new_parts: vec![SourceSpan::new(file, fragment)],
                edits: vec![SourceEdit::Insert {
                    new: SourceRef::new(Side::New, SourceSpan::new(file, fragment)),
                }],
            });
        }
    }

    // Matched and deleted entities.
    for index in 0..old.entity_count() {
        let old_id = EntityId(index as u32);
        if old.entity(old_id).is_root() {
            continue;
        }
        match old_to_match.get(&old_id) {
            Some(entry) => {
                let old_attachment = attachment_range(old, old_id);
                let new_attachment = attachment_range(new, entry.new);
                let old_header = header_region(old, old_id);
                let new_header = header_region(new, entry.new);
                compare_region(
                    old,
                    new,
                    old_id,
                    entry.new,
                    ComparisonOwner::Match(entry.id),
                    old_attachment,
                    new_attachment,
                    &mut units,
                    &mut modified,
                );
                compare_region(
                    old,
                    new,
                    old_id,
                    entry.new,
                    ComparisonOwner::Match(entry.id),
                    old_header,
                    new_header,
                    &mut units,
                    &mut modified,
                );
                let old_excluded: Vec<ByteRange> =
                    old_attachment.into_iter().chain(old_header).collect();
                let new_excluded: Vec<ByteRange> =
                    new_attachment.into_iter().chain(new_header).collect();
                compare_gaps(
                    old,
                    new,
                    old_id,
                    entry.new,
                    ComparisonOwner::Match(entry.id),
                    &old_to_match,
                    &old_excluded,
                    &new_excluded,
                    &mut units,
                    &mut modified,
                    &mut bounded_alignments,
                );
                modified.entry(entry.id).or_insert(false);
            }
            None => {
                let file = old.file_of(old_id);
                for fragment in old.owned_fragments(old_id) {
                    units.push(Unit {
                        owner: ComparisonOwner::DeletedEntity(old_id),
                        old_parts: vec![SourceSpan::new(file, fragment)],
                        new_parts: Vec::new(),
                        edits: vec![SourceEdit::Delete {
                            old: SourceRef::new(Side::Old, SourceSpan::new(file, fragment)),
                        }],
                    });
                }
            }
        }
    }

    // Added entities.
    for index in 0..new.entity_count() {
        let new_id = EntityId(index as u32);
        if new.entity(new_id).is_root() || new_matched.contains(&new_id) {
            continue;
        }
        let file = new.file_of(new_id);
        for fragment in new.owned_fragments(new_id) {
            units.push(Unit {
                owner: ComparisonOwner::AddedEntity(new_id),
                old_parts: Vec::new(),
                new_parts: vec![SourceSpan::new(file, fragment)],
                edits: vec![SourceEdit::Insert {
                    new: SourceRef::new(Side::New, SourceSpan::new(file, fragment)),
                }],
            });
        }
    }

    let comparisons = units
        .into_iter()
        .enumerate()
        .map(|(index, unit)| SourceComparison {
            id: ComparisonId(index as u32),
            owner: unit.owner,
            old_parts: unit.old_parts,
            new_parts: unit.new_parts,
            edits: unit.edits,
        })
        .collect();

    let mut diagnostics = Vec::new();
    if bounded_alignments > 0 {
        diagnostics.push(Diagnostic::info(
            format!(
                "{bounded_alignments} container comparison(s) used bounded positional gap alignment"
            ),
            None,
            None,
        ));
    }

    LocalResult {
        comparisons,
        modified,
        diagnostics,
    }
}

// Keep the declaration line's indentation with its header in the edit
// script. The syntax node itself still starts at its first token.
fn header_start(forest: &SourceForest, entity: EntityId) -> u64 {
    let extent = forest.entity(entity).extent;
    let prefix = forest.source(
        forest.file_of(entity),
        ByteRange::new(extent.full.start, extent.core.start),
    );
    let spaces = prefix
        .iter()
        .rev()
        .take_while(|b| matches!(b, b' ' | b'\t'))
        .count();
    extent.core.start - spaces as u64
}

fn attachment_range(forest: &SourceForest, entity: EntityId) -> Option<ByteRange> {
    let start = forest.entity(entity).extent.full.start;
    let end = header_start(forest, entity);
    (start < end).then(|| ByteRange::new(start, end))
}

fn header_region(forest: &SourceForest, entity: EntityId) -> Option<ByteRange> {
    let extent = forest.entity(entity).extent;
    let header = extent.header?;
    if header.start < extent.core.start || header.end > extent.full.end || header.is_empty() {
        return None;
    }
    // A header-less entity may still contain child declarations inside its
    // core (for example an enum variant with named fields). Never split a
    // hunk across a child extent.
    if forest.children(entity).any(|child| {
        let child = forest.entity(child).extent.full;
        child.start < header.end && header.start < child.end
    }) {
        return None;
    }
    Some(ByteRange::new(header_start(forest, entity), header.end))
}

#[expect(
    clippy::too_many_arguments,
    reason = "keep old and new span inputs explicit"
)]
fn compare_region(
    old: &SourceForest,
    new: &SourceForest,
    old_entity: EntityId,
    new_entity: EntityId,
    owner: ComparisonOwner,
    old_range: Option<ByteRange>,
    new_range: Option<ByteRange>,
    units: &mut Vec<Unit>,
    modified: &mut BTreeMap<MatchId, bool>,
) {
    if old_range.is_none() && new_range.is_none() {
        return;
    }
    let old_file = old.file_of(old_entity);
    let new_file = new.file_of(new_entity);
    let old_parts: Vec<SourceSpan> = old_range
        .map(|range| SourceSpan::new(old_file, range))
        .into_iter()
        .collect();
    let new_parts: Vec<SourceSpan> = new_range
        .map(|range| SourceSpan::new(new_file, range))
        .into_iter()
        .collect();
    let significant_indentation = old
        .file_syntax(old_file)
        .is_some_and(|syntax| syntax.significant_indentation)
        || new
            .file_syntax(new_file)
            .is_some_and(|syntax| syntax.significant_indentation);
    let (edits, changed) = match (old_range, new_range) {
        (Some(old_range), Some(new_range)) => diff_spans(
            Side::Old,
            old_file,
            old_range,
            old.source(old_file, old_range),
            old.tokens(old_file),
            Side::New,
            new_file,
            new_range,
            new.source(new_file, new_range),
            new.tokens(new_file),
            significant_indentation,
        ),
        (Some(old_range), None) => (
            vec![SourceEdit::Delete {
                old: SourceRef::new(Side::Old, SourceSpan::new(old_file, old_range)),
            }],
            true,
        ),
        (None, Some(new_range)) => (
            vec![SourceEdit::Insert {
                new: SourceRef::new(Side::New, SourceSpan::new(new_file, new_range)),
            }],
            true,
        ),
        (None, None) => return,
    };
    if changed && let ComparisonOwner::Match(match_id) = owner {
        *modified.entry(match_id).or_insert(false) = true;
    }
    units.push(Unit {
        owner,
        old_parts,
        new_parts,
        edits,
    });
}
