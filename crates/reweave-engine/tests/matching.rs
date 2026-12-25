//! Integration checks for matching.

#[path = "matching/edits.rs"]
mod edits;
#[path = "matching/inventory.rs"]
mod inventory;
#[path = "matching/languages.rs"]
mod languages;
#[path = "matching/members.rs"]
mod members;
#[path = "matching/movement.rs"]
mod movement;

use reweave_engine::{MatchOptions, correspond, diff};
use reweave_model::{
    ByteRange, ComparisonOwner, Entity, EntityCategory, EntityChange, EntityExtent, EntityId,
    EntityMatch, EntryKind, FileId, MatchId, MatchRole, MatchState, RepoPath, RepositoryDiff,
    SourceEdit, SourceFile, SourceForest, SourcePart, Token, TokenClass, forest::file_root,
};
use reweave_parse::{ProfileSet, extract};

fn forest(files: &[(&str, &str)]) -> SourceForest {
    let files = files
        .iter()
        .map(|(path, text)| {
            SourceFile::new(RepoPath::new(*path).unwrap(), text.as_bytes().to_vec())
        })
        .collect();
    extract(files, &ProfileSet::builtin().unwrap())
}

fn run(old: &[(&str, &str)], new: &[(&str, &str)]) -> RepositoryDiff {
    let result = diff(forest(old), forest(new), &MatchOptions::default()).unwrap();
    assert!(result.coverage.complete, "{:?}", result.coverage.errors);
    result.into_inner()
}

fn change<'a>(diff: &'a RepositoryDiff, old_name: &str) -> &'a EntityChange {
    diff.changes
        .iter()
        .find(|change| change.old_name.as_deref() == Some(old_name))
        .unwrap_or_else(|| panic!("no change for `{old_name}`"))
}

fn match_for<'a>(diff: &'a RepositoryDiff, name: &str) -> &'a EntityMatch {
    diff.matches
        .iter()
        .find(|entry| diff.new.entity_name(entry.new) == Some(name))
        .unwrap_or_else(|| panic!("no match for `{name}`"))
}

fn edits_text(diff: &RepositoryDiff, match_id: MatchId) -> Vec<String> {
    let comparison_owner = ComparisonOwner::Match(match_id);
    let mut out = Vec::new();
    for comparison in &diff.comparisons {
        if comparison.owner != comparison_owner {
            continue;
        }
        for edit in &comparison.edits {
            match edit {
                SourceEdit::Delete { old } => {
                    let bytes = &diff.old.file(old.span.file).bytes[old.span.range.as_usize()];
                    out.push(format!("-{}", String::from_utf8_lossy(bytes).trim_end()));
                }
                SourceEdit::Insert { new } => {
                    let bytes = &diff.new.file(new.span.file).bytes[new.span.range.as_usize()];
                    out.push(format!("+{}", String::from_utf8_lossy(bytes).trim_end()));
                }
                SourceEdit::Indentation { .. } | SourceEdit::Equal { .. } => {}
            }
        }
    }
    out
}
