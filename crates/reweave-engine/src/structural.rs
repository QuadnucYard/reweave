//! Independent structural change properties derived from accepted matches.

mod copies;
mod distributions;

use std::collections::{BTreeMap, BTreeSet, HashMap};

use reweave_model::{
    ChangeProperties, Diagnostic, Distribution, EntityCategory, EntityChange, EntityId,
    EntityMatch, FileId, MatchId, SourceForest,
};

#[derive(Debug, Default)]
pub struct StructuralResult {
    pub changes: Vec<EntityChange>,
    pub splits: Vec<Distribution>,
    pub consolidations: Vec<Distribution>,
    pub diagnostics: Vec<Diagnostic>,
}

pub fn analyze(
    old: &SourceForest,
    new: &SourceForest,
    matches: &[EntityMatch],
    root_matches: &BTreeMap<FileId, FileId>,
    modified: &BTreeMap<MatchId, bool>,
) -> StructuralResult {
    let mut diagnostics = Vec::new();
    let old_to_match: HashMap<EntityId, &EntityMatch> =
        matches.iter().map(|entry| (entry.old, entry)).collect();
    let new_to_match: HashMap<EntityId, &EntityMatch> =
        matches.iter().map(|entry| (entry.new, entry)).collect();

    let old_ordinals = ordinals(old);
    let new_ordinals = ordinals(new);

    let mut reordered: BTreeSet<MatchId> = BTreeSet::new();
    let mut parent_pairs: Vec<(EntityId, EntityId)> = Vec::new();
    for (old_file, new_file) in root_matches {
        parent_pairs.push((old.root(*old_file), new.root(*new_file)));
    }
    for entry in matches {
        if old.entity(entry.old).is_root() || new.entity(entry.new).is_root() {
            continue;
        }
        parent_pairs.push((entry.old, entry.new));
    }
    for (old_parent, new_parent) in parent_pairs {
        mark_reordered(
            old,
            new,
            old_parent,
            new_parent,
            &old_to_match,
            &new_ordinals,
            &mut reordered,
        );
    }

    let mut changes: Vec<EntityChange> = Vec::new();

    for index in 0..old.entity_count() {
        let old_id = EntityId(index as u32);
        if old.entity(old_id).is_root() {
            continue;
        }
        let old_file = old.file_of(old_id);
        match old_to_match.get(&old_id) {
            Some(entry) => {
                let new_id = entry.new;
                let new_file = new.file_of(new_id);
                let old_parent = old.parent(old_id);
                let new_parent = new.parent(new_id);
                let path_relocated = old.file(old_file).path != new.file(new_file).path;
                let (reparented, expected_root_move) = parent_mapping(
                    old,
                    new,
                    old_id,
                    new_id,
                    old_parent,
                    new_parent,
                    root_matches,
                    &old_to_match,
                );
                let member_reparented =
                    old.entity(old_id).category == EntityCategory::Member && reparented;
                let relocated = path_relocated || member_reparented;
                let inherited = path_relocated && !reparented && expected_root_move;
                let renamed = match (
                    old.entity(old_id).name.as_deref(),
                    new.entity(new_id).name.as_deref(),
                ) {
                    (Some(left), Some(right)) => left != right,
                    _ => false,
                };
                let properties = ChangeProperties {
                    relocated: relocated && !inherited,
                    inherited_relocation: inherited,
                    renamed,
                    reparented,
                    reordered: reordered.contains(&entry.id),
                    modified: modified.get(&entry.id).copied().unwrap_or(false),
                    added: false,
                    deleted: false,
                };
                changes.push(EntityChange {
                    match_id: Some(entry.id),
                    possible_copy_of: None,
                    old: Some(old_id),
                    new: Some(new_id),
                    old_path: Some(old.file(old_file).path.to_string()),
                    new_path: Some(new.file(new_file).path.to_string()),
                    old_name: old.entity(old_id).name.as_deref().map(str::to_owned),
                    new_name: new.entity(new_id).name.as_deref().map(str::to_owned),
                    old_ordinal: old_ordinals.get(&old_id).copied(),
                    new_ordinal: new_ordinals.get(&new_id).copied(),
                    properties,
                });
            }
            None => {
                changes.push(EntityChange {
                    match_id: None,
                    possible_copy_of: None,
                    old: Some(old_id),
                    new: None,
                    old_path: Some(old.file(old_file).path.to_string()),
                    new_path: None,
                    old_name: old.entity(old_id).name.as_deref().map(str::to_owned),
                    new_name: None,
                    old_ordinal: old_ordinals.get(&old_id).copied(),
                    new_ordinal: None,
                    properties: ChangeProperties {
                        deleted: true,
                        ..ChangeProperties::default()
                    },
                });
            }
        }
    }

    let retained = copies::retained(old, new, matches);
    for index in 0..new.entity_count() {
        let new_id = EntityId(index as u32);
        if new.entity(new_id).is_root() || new_to_match.contains_key(&new_id) {
            continue;
        }
        let new_file = new.file_of(new_id);
        changes.push(EntityChange {
            match_id: None,
            old: None,
            new: Some(new_id),
            possible_copy_of: retained.get(&copies::key(new, new_id)).copied().flatten(),
            old_path: None,
            new_path: Some(new.file(new_file).path.to_string()),
            old_name: None,
            new_name: new.entity(new_id).name.as_deref().map(str::to_owned),
            old_ordinal: None,
            new_ordinal: new_ordinals.get(&new_id).copied(),
            properties: ChangeProperties {
                added: true,
                ..ChangeProperties::default()
            },
        });
    }

    if changes.is_empty() {
        diagnostics.push(Diagnostic::info("no entity changes", None, None));
    }

    let (splits, consolidations) = distributions::group(old, new, matches);
    StructuralResult {
        changes,
        splits,
        consolidations,
        diagnostics,
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "keep old and new span inputs explicit"
)]
fn parent_mapping(
    old: &SourceForest,
    new: &SourceForest,
    old_id: EntityId,
    new_id: EntityId,
    old_parent: Option<EntityId>,
    new_parent: Option<EntityId>,
    root_matches: &BTreeMap<FileId, FileId>,
    old_to_match: &HashMap<EntityId, &EntityMatch>,
) -> (bool, bool) {
    let Some(old_parent) = old_parent else {
        return (false, false);
    };
    let parent_file = old.file_of(old_parent);
    if old.entity(old_parent).is_root() {
        let expected = root_matches
            .get(&parent_file)
            .map(|new_file| new.root(*new_file));
        let root_moved = root_matches
            .get(&parent_file)
            .is_some_and(|new_file| new.file(*new_file).path != old.file(parent_file).path);
        return match expected {
            Some(expected) => (
                new_parent != Some(expected),
                root_moved && new_parent == Some(expected),
            ),
            None => (false, false),
        };
    }
    match old_to_match.get(&old_parent) {
        Some(parent_match) => {
            let expected = Some(parent_match.new);
            let expected_file = new.file_of(parent_match.new);
            let parent_moved = new.file(expected_file).path != old.file(parent_file).path;
            let child_moved =
                old.file(old.file_of(old_id)).path != new.file(new.file_of(new_id)).path;
            (
                new_parent != expected,
                parent_moved && new_parent == expected && child_moved,
            )
        }
        None => {
            let old_identity = entity_identity(old, old_parent);
            let new_identity = new_parent.map(|parent| entity_identity(new, parent));
            let reparented = new_identity != Some(old_identity);
            (reparented, false)
        }
    }
}

fn entity_identity(
    forest: &SourceForest,
    entity: EntityId,
) -> (Option<String>, Option<String>, EntityCategory) {
    let entity = forest.entity(entity);
    (
        entity.name.as_deref().map(str::to_owned),
        entity.owner.as_deref().map(str::to_owned),
        entity.category,
    )
}

fn ordinals(forest: &SourceForest) -> HashMap<EntityId, u32> {
    let mut result = HashMap::new();
    for index in 0..forest.entity_count() {
        let parent = EntityId(index as u32);
        for (ordinal, child) in forest.children(parent).enumerate() {
            result.insert(child, ordinal as u32);
        }
    }
    result
}

fn mark_reordered(
    old: &SourceForest,
    new: &SourceForest,
    old_parent: EntityId,
    new_parent: EntityId,
    old_to_match: &HashMap<EntityId, &EntityMatch>,
    new_ordinals: &HashMap<EntityId, u32>,
    reordered: &mut BTreeSet<MatchId>,
) {
    let mut sequence: Vec<(u32, MatchId)> = Vec::new();
    for old_child in old.children(old_parent) {
        let Some(entry) = old_to_match.get(&old_child) else {
            continue;
        };
        if new.parent(entry.new) != Some(new_parent) {
            continue;
        }
        let Some(ordinal) = new_ordinals.get(&entry.new).copied() else {
            continue;
        };
        sequence.push((ordinal, entry.id));
    }
    if sequence.len() < 2 {
        return;
    }
    let values: Vec<u32> = sequence.iter().map(|(ordinal, _)| *ordinal).collect();
    let keep = longest_increasing_subsequence(&values);
    let keep: BTreeSet<usize> = keep.into_iter().collect();
    for (index, (_, match_id)) in sequence.into_iter().enumerate() {
        if !keep.contains(&index) {
            reordered.insert(match_id);
        }
    }
}

/// Longest strictly increasing subsequence; returns kept indices.
pub(crate) fn longest_increasing_subsequence(values: &[u32]) -> Vec<usize> {
    let mut tails: Vec<usize> = Vec::new();
    let mut previous = vec![None; values.len()];
    for (i, value) in values.iter().enumerate() {
        let slot = tails.partition_point(|&j| values[j] < *value);
        if slot > 0 {
            previous[i] = Some(tails[slot - 1]);
        }
        if slot == tails.len() {
            tails.push(i);
        } else {
            tails[slot] = i;
        }
    }
    let mut result = Vec::with_capacity(tails.len());
    let mut current = tails.last().copied();
    while let Some(i) = current {
        result.push(i);
        current = previous[i];
    }
    result.reverse();
    result
}
