//! Coverage and consistency verification for the canonical diff.

use std::collections::{BTreeMap, BTreeSet};

use reweave_model::{
    ByteRange, ComparisonOwner, CoverageReport, EntityId, FileId, MatchId, RepositoryDiff, Side,
    SourceComparison, SourceEdit, SourceForest, SourcePart, SourceRef, SourceSpan,
    indentation_only, verify::verify_forest,
};

/// Check both forests, one-to-one matches, coverage and exact script consumption.
pub fn verify_diff(diff: &RepositoryDiff) -> CoverageReport {
    let mut errors = Vec::new();

    for error in verify_forest(&diff.old) {
        errors.push(format!("old forest: {error}"));
    }
    for error in verify_forest(&diff.new) {
        errors.push(format!("new forest: {error}"));
    }

    if !errors.is_empty() {
        return CoverageReport {
            complete: false,
            errors,
        };
    }
    let mut old_seen: BTreeSet<EntityId> = BTreeSet::new();
    let mut new_seen: BTreeSet<EntityId> = BTreeSet::new();
    let match_ids: BTreeSet<MatchId> = diff.matches.iter().map(|entry| entry.id).collect();
    for entry in &diff.matches {
        if !old_seen.insert(entry.old) {
            errors.push(format!(
                "old entity {:?} has more than one primary match",
                entry.old
            ));
        }
        if !new_seen.insert(entry.new) {
            errors.push(format!(
                "new entity {:?} has more than one primary match",
                entry.new
            ));
        }
        if (entry.old.0 as usize) >= diff.old.entity_count()
            || (entry.new.0 as usize) >= diff.new.entity_count()
        {
            errors.push(format!("match {:?} references an invalid entity", entry.id));
            continue;
        }
        if diff.old.entity(entry.old).category != diff.new.entity(entry.new).category {
            errors.push(format!(
                "match {:?} relates incompatible entity categories",
                entry.id
            ));
        }
    }

    let mut old_parts: Vec<(FileId, ByteRange)> = Vec::new();
    let mut new_parts: Vec<(FileId, ByteRange)> = Vec::new();

    for comparison in &diff.comparisons {
        if let Err(error) = verify_comparison(diff, comparison, &match_ids) {
            errors.push(format!("comparison {:?}: {error}", comparison.id));
        }
        old_parts.extend(
            comparison
                .old_parts
                .iter()
                .map(|part| (part.file, part.range)),
        );
        new_parts.extend(
            comparison
                .new_parts
                .iter()
                .map(|part| (part.file, part.range)),
        );
    }

    check_partition(&diff.old, &mut old_parts, "old", &mut errors);
    check_partition(&diff.new, &mut new_parts, "new", &mut errors);

    CoverageReport {
        complete: errors.is_empty(),
        errors,
    }
}

fn check_partition(
    forest: &SourceForest,
    parts: &mut [(FileId, ByteRange)],
    side: &str,
    errors: &mut Vec<String>,
) {
    parts.sort_by_key(|(file, range)| (file.0, range.start, range.end));
    let mut by_file: BTreeMap<FileId, Vec<ByteRange>> = BTreeMap::new();
    for (file, range) in parts.iter() {
        if (file.0 as usize) >= forest.files().len() {
            errors.push(format!("{side} comparison part references an invalid file"));
            continue;
        }
        if range.end > forest.file(*file).len() {
            errors.push(format!(
                "{side} comparison part {file:?}:{}..{} exceeds its file",
                range.start, range.end
            ));
            continue;
        }
        by_file.entry(*file).or_default().push(*range);
    }

    for (index, file) in forest.files().iter().enumerate() {
        let file_id = FileId(index as u32);
        let ranges = by_file.remove(&file_id).unwrap_or_default();
        let mut cursor = 0u64;
        for range in ranges {
            if range.start != cursor {
                errors.push(format!(
                    "{side} file {}: canonical accounting has a gap or overlap at {cursor}..{}",
                    file.path, range.start
                ));
            }
            if range.end < range.start {
                errors.push(format!(
                    "{side} file {}: inverted comparison range",
                    file.path
                ));
            }
            cursor = cursor.max(range.end);
        }
        if cursor != file.len() {
            errors.push(format!(
                "{side} file {}: canonical accounting ends at {cursor}, file length is {}",
                file.path,
                file.len()
            ));
        }
    }
}

fn verify_comparison(
    diff: &RepositoryDiff,
    comparison: &SourceComparison,
    match_ids: &BTreeSet<MatchId>,
) -> Result<(), String> {
    verify_owner(diff, comparison, match_ids)?;

    validate_parts(&diff.old, &comparison.old_parts, "old")?;
    validate_parts(&diff.new, &comparison.new_parts, "new")?;

    let mut old_progress = Progress::new();
    let mut new_progress = Progress::new();
    for edit in &comparison.edits {
        match edit {
            SourceEdit::Equal { old, new } => {
                if old.side != Side::Old || new.side != Side::New {
                    return Err("Equal edit has the wrong side qualification".into());
                }
                old_progress.consume(&comparison.old_parts, old)?;
                new_progress.consume(&comparison.new_parts, new)?;
                let old_bytes = slice(&diff.old, old)?;
                let new_bytes = slice(&diff.new, new)?;
                if old_bytes != new_bytes {
                    return Err(format!(
                        "Equal edit compares different bytes in {:?}",
                        comparison.owner
                    ));
                }
            }
            SourceEdit::Delete { old } => {
                if old.side != Side::Old {
                    return Err("Delete edit has the wrong side qualification".into());
                }
                old_progress.consume(&comparison.old_parts, old)?;
            }
            SourceEdit::Insert { new } => {
                if new.side != Side::New {
                    return Err("Insert edit has the wrong side qualification".into());
                }
                new_progress.consume(&comparison.new_parts, new)?;
            }
            SourceEdit::Indentation { old, new } => {
                if old.side != Side::Old || new.side != Side::New {
                    return Err("Indentation edit has the wrong side qualification".into());
                }
                old_progress.consume(&comparison.old_parts, old)?;
                new_progress.consume(&comparison.new_parts, new)?;
                if !indentation_only(slice(&diff.old, old)?, slice(&diff.new, new)?) {
                    return Err("Indentation edit compares more than leading indentation".into());
                }
            }
        }
    }
    old_progress.finish(&comparison.old_parts, "old")?;
    new_progress.finish(&comparison.new_parts, "new")?;
    Ok(())
}

fn verify_owner(
    diff: &RepositoryDiff,
    comparison: &SourceComparison,
    match_ids: &BTreeSet<MatchId>,
) -> Result<(), String> {
    let (old, new) = match comparison.owner {
        ComparisonOwner::Match(id) if match_ids.contains(&id) => {
            let pair = diff.match_by_id(id).ok_or("unknown match")?;
            (Some(pair.old), Some(pair.new))
        }
        ComparisonOwner::DeletedEntity(id) => (Some(id), None),
        ComparisonOwner::AddedEntity(id) => (None, Some(id)),
        ComparisonOwner::Root(file) => {
            let &other = diff.root_matches.get(&file).ok_or("unpaired file")?;
            (Some(root(&diff.old, file)?), Some(root(&diff.new, other)?))
        }
        ComparisonOwner::OldFileRoot(file) => (Some(root(&diff.old, file)?), None),
        ComparisonOwner::NewFileRoot(file) => (None, Some(root(&diff.new, file)?)),
        _ => return Err("unknown match".into()),
    };
    for (forest, id, parts) in [
        (&diff.old, old, &comparison.old_parts),
        (&diff.new, new, &comparison.new_parts),
    ] {
        if let Some(id) = id {
            if id.0 as usize >= forest.entity_count() {
                return Err("unknown owner".into());
            }
            let layout = &forest.entity(id).layout;
            for part in parts {
                let slot = layout.partition_point(|entry| match entry {
                    SourcePart::Fragment(range) => range.end <= part.range.start,
                    SourcePart::Child(child) => {
                        forest.entity(*child).extent.full.end <= part.range.start
                    }
                });
                if forest.file_of(id) != part.file
                    || !matches!(layout.get(slot),Some(SourcePart::Fragment(range)) if range.contains_range(part.range))
                {
                    return Err("comparison crosses a child or belongs to another owner".into());
                }
            }
        } else if !parts.is_empty() {
            return Err("unexpected parts on absent side".into());
        }
    }
    Ok(())
}

fn root(forest: &SourceForest, file: FileId) -> Result<EntityId, String> {
    forest
        .files()
        .get(file.0 as usize)
        .map(|_| forest.root(file))
        .ok_or_else(|| "unknown root".into())
}

fn validate_parts(forest: &SourceForest, parts: &[SourceSpan], side: &str) -> Result<(), String> {
    let mut previous: Option<SourceSpan> = None;
    for part in parts {
        if (part.file.0 as usize) >= forest.files().len() {
            return Err(format!("{side} comparison part references an invalid file"));
        }
        if part.range.start >= part.range.end || part.range.end > forest.file(part.file).len() {
            return Err(format!("{side} comparison part is outside its file"));
        }
        if let Some(previous) = previous {
            if previous.file == part.file && previous.range.end > part.range.start {
                return Err(format!("{side} comparison parts overlap"));
            }
            if previous.file > part.file
                || (previous.file == part.file && previous.range.start > part.range.start)
            {
                return Err(format!("{side} comparison parts are not sorted"));
            }
        }
        previous = Some(*part);
    }
    Ok(())
}

struct Progress {
    part: usize,
    offset: u64,
}

impl Progress {
    fn new() -> Self {
        Self { part: 0, offset: 0 }
    }

    fn consume(&mut self, parts: &[SourceSpan], reference: &SourceRef) -> Result<(), String> {
        let Some(part) = parts.get(self.part) else {
            return Err("edit consumes bytes past the declared parts".into());
        };
        if part.file != reference.span.file {
            return Err("edit references a different file than its comparison part".into());
        }
        let expected_start = part.range.start + self.offset;
        if reference.span.range.start != expected_start {
            return Err(format!(
                "edit starts at {} but the next unconsumed offset is {expected_start}",
                reference.span.range.start
            ));
        }
        if reference.span.range.start >= reference.span.range.end {
            return Err("empty or inverted edit".into());
        }
        if reference.span.range.end > part.range.end {
            return Err("edit crosses a comparison part boundary".into());
        }
        self.offset += reference.span.range.len();
        if self.offset == part.range.len() {
            self.part += 1;
            self.offset = 0;
        }
        Ok(())
    }

    fn finish(&self, parts: &[SourceSpan], side: &str) -> Result<(), String> {
        if self.part != parts.len() {
            return Err(format!(
                "{side} comparison parts were not consumed exactly ({}/{})",
                self.part,
                parts.len()
            ));
        }
        Ok(())
    }
}

fn slice<'a>(forest: &'a SourceForest, reference: &SourceRef) -> Result<&'a [u8], String> {
    if (reference.span.file.0 as usize) >= forest.files().len() {
        return Err("edit references an invalid file".into());
    }
    let file = forest.file(reference.span.file);
    if reference.span.range.end > file.len() {
        return Err("edit range is outside its file".into());
    }
    Ok(&file.bytes[reference.span.range.as_usize()])
}
