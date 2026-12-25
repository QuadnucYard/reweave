//! Select visible sections and identify unmatched wrappers.

use reweave_model::FileSyntax;

use super::*;

pub(super) fn matched_container_is_boundary_only(
    diff: &RepositoryDiff,
    caches: &Caches,
    by_owner: &BTreeMap<ComparisonOwner, Vec<&SourceComparison>>,
    change: &EntityChange,
) -> bool {
    if change.match_id.is_none() || !change_is_container(diff, change) {
        return false;
    }
    let Some(comparisons) = by_owner.get(&ComparisonOwner::Match(change.match_id.unwrap())) else {
        return false;
    };
    !comparisons.is_empty()
        && comparisons
            .iter()
            .all(|comparison| comparison_is_boundary_only(diff, caches, comparison))
}

pub(super) fn comparison_is_boundary_only(
    diff: &RepositoryDiff,
    caches: &Caches,
    comparison: &SourceComparison,
) -> bool {
    let boundary_chars = owner_boundary_chars(diff, comparison.owner);
    display_lines_are_boundary_only(&display_lines(diff, caches, comparison), boundary_chars)
}

pub(super) fn owner_boundary_chars(diff: &RepositoryDiff, owner: ComparisonOwner) -> &[char] {
    owner_syntax(diff, owner).map_or(&[], |syntax| &syntax.boundary_chars)
}

pub(super) fn owner_intraline_ignored_tokens(
    diff: &RepositoryDiff,
    owner: ComparisonOwner,
) -> &[Box<str>] {
    owner_syntax(diff, owner).map_or(&[], |syntax| &syntax.intraline_ignored_tokens)
}

fn owner_syntax(diff: &RepositoryDiff, owner: ComparisonOwner) -> Option<&FileSyntax> {
    match owner {
        ComparisonOwner::Match(id) => diff.match_by_id(id).and_then(|entry| {
            diff.new
                .file_syntax(diff.new.file_of(entry.new))
                .or_else(|| diff.old.file_syntax(diff.old.file_of(entry.old)))
        }),
        ComparisonOwner::DeletedEntity(entity) => diff.old.file_syntax(diff.old.file_of(entity)),
        ComparisonOwner::AddedEntity(entity) => diff.new.file_syntax(diff.new.file_of(entity)),
        ComparisonOwner::Root(file) => diff.old.file_syntax(file).or_else(|| {
            diff.root_matches
                .get(&file)
                .and_then(|&new_file| diff.new.file_syntax(new_file))
        }),
        ComparisonOwner::OldFileRoot(file) => diff.old.file_syntax(file),
        ComparisonOwner::NewFileRoot(file) => diff.new.file_syntax(file),
    }
}

pub(super) fn display_lines_are_boundary_only(lines: &[Display], boundary_chars: &[char]) -> bool {
    lines.iter().filter(|line| line.changed).all(|line| {
        let text = line.text.trim();
        text.is_empty() || text.chars().all(|ch| boundary_chars.contains(&ch))
    })
}

pub(super) fn comparison_owner_has_children(diff: &RepositoryDiff, owner: ComparisonOwner) -> bool {
    match owner {
        ComparisonOwner::Match(id) => diff.match_by_id(id).is_some_and(|entry| {
            diff.old.children(entry.old).next().is_some()
                || diff.new.children(entry.new).next().is_some()
        }),
        ComparisonOwner::DeletedEntity(entity) => diff.old.children(entity).next().is_some(),
        ComparisonOwner::AddedEntity(entity) => diff.new.children(entity).next().is_some(),
        ComparisonOwner::Root(file) => diff.old.children(diff.old.root(file)).next().is_some(),
        ComparisonOwner::OldFileRoot(_) | ComparisonOwner::NewFileRoot(_) => false,
    }
}

pub(super) fn change_is_container(diff: &RepositoryDiff, change: &EntityChange) -> bool {
    change
        .new
        .map(|entity| diff.new.entity(entity).category)
        .or_else(|| change.old.map(|entity| diff.old.entity(entity).category))
        == Some(EntityCategory::Container)
}

pub(super) fn matched_descendant_flags(diff: &RepositoryDiff, old_side: bool) -> Vec<bool> {
    let mut flags = vec![
        false;
        if old_side {
            diff.old.entity_count()
        } else {
            diff.new.entity_count()
        }
    ];
    for entry in &diff.matches {
        let (forest, start) = if old_side {
            (&diff.old, entry.old)
        } else {
            (&diff.new, entry.new)
        };
        let mut parent = forest.parent(start);
        while let Some(entity) = parent {
            let index = entity.0 as usize;
            if flags[index] {
                break;
            }
            flags[index] = true;
            parent = forest.parent(entity);
        }
    }
    flags
}

pub(super) fn group_comparisons(
    diff: &RepositoryDiff,
) -> BTreeMap<ComparisonOwner, Vec<&SourceComparison>> {
    let mut by_owner: BTreeMap<ComparisonOwner, Vec<&SourceComparison>> = BTreeMap::new();
    for comparison in &diff.comparisons {
        by_owner
            .entry(comparison.owner)
            .or_default()
            .push(comparison);
    }

    by_owner
}
