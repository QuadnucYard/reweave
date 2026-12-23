//! Anchor identical inputs and align file-level residuals.

use std::collections::{BTreeMap, BTreeSet};

use reweave_model::{EntityId, EntityMatch, FileId, SourceForest};

/// Pair entities in files that are byte-identical at the same path. The
/// extractor is deterministic for identical bytes and profile, so recursive
/// child order is the stable structural correspondence.
pub(super) fn stable_entity_pairs(
    old: &SourceForest,
    new: &SourceForest,
) -> (BTreeMap<EntityId, EntityId>, usize) {
    let mut pairs = BTreeMap::new();
    let mut failures = 0usize;
    for (index, old_file) in old.files().iter().enumerate() {
        let Some(new_file_id) = new.file_by_path(&old_file.path) else {
            continue;
        };
        let new_file = new.file(new_file_id);
        if old_file.kind != new_file.kind || old_file.bytes != new_file.bytes {
            continue;
        }
        let old_file_id = FileId(index as u32);
        let mut local = BTreeMap::new();
        if pair_children(
            old,
            old.root(old_file_id),
            new,
            new.root(new_file_id),
            &mut local,
        ) {
            pairs.extend(local);
        } else {
            failures += 1;
        }
    }
    (pairs, failures)
}

fn pair_children(
    old: &SourceForest,
    old_parent: EntityId,
    new: &SourceForest,
    new_parent: EntityId,
    pairs: &mut BTreeMap<EntityId, EntityId>,
) -> bool {
    let old_children: Vec<EntityId> = old.children(old_parent).collect();
    let new_children: Vec<EntityId> = new.children(new_parent).collect();
    if old_children.len() != new_children.len() {
        return false;
    }
    for (old_child, new_child) in old_children.into_iter().zip(new_children) {
        let old_entity = old.entity(old_child);
        let new_entity = new.entity(new_child);
        if old_entity.category != new_entity.category
            || old_entity.syntax_kind != new_entity.syntax_kind
            || old_entity.extent.core != new_entity.extent.core
            || old_entity.extent.full != new_entity.extent.full
        {
            return false;
        }
        pairs.insert(old_child, new_child);
        if !pair_children(old, old_child, new, new_child, pairs) {
            return false;
        }
    }
    true
}

pub(super) fn match_roots(
    old: &SourceForest,
    new: &SourceForest,
    matches: &[EntityMatch],
) -> BTreeMap<FileId, FileId> {
    let mut result = BTreeMap::new();
    let mut used_new: BTreeSet<FileId> = BTreeSet::new();

    for old_file in old.files().iter() {
        let old_id = old.file_by_path(&old_file.path);
        let Some(old_id) = old_id else {
            continue;
        };
        if let Some(new_id) = new.file_by_path(&old_file.path) {
            result.insert(old_id, new_id);
            used_new.insert(new_id);
        }
    }

    // Complete, unique byte-for-byte renames also cover opaque inputs.
    let unique = |forest: &SourceForest, paired: &BTreeSet<FileId>| {
        let mut by_blob = BTreeMap::new();
        for (i, f) in forest.files().iter().enumerate() {
            let id = FileId(i as u32);
            if !paired.contains(&id) {
                by_blob
                    .entry((f.kind.as_str(), *blake3::hash(&f.bytes).as_bytes()))
                    .and_modify(|slot| *slot = None)
                    .or_insert(Some(id));
            }
        }
        by_blob
    };
    let destinations = unique(new, &used_new);
    for (blob, source) in unique(old, &result.keys().copied().collect()) {
        if let (Some(a), Some(Some(&b))) = (source, destinations.get(&blob).map(Option::as_ref))
            && old.file(a).bytes == new.file(b).bytes
        {
            result.insert(a, b);
            used_new.insert(b);
        }
    }
    let mut overlap: BTreeMap<(FileId, FileId), u32> = BTreeMap::new();
    for entry in matches {
        let old_file = old.file_of(entry.old);
        let new_file = new.file_of(entry.new);
        if old.parent(entry.old) != Some(old.root(old_file))
            || new.parent(entry.new) != Some(new.root(new_file))
        {
            continue;
        }
        if result
            .get(&old_file)
            .is_some_and(|mapped| *mapped == new_file)
        {
            continue;
        }
        *overlap.entry((old_file, new_file)).or_insert(0) += 1;
    }

    let mut pairs: Vec<((FileId, FileId), u32)> = overlap.into_iter().collect();
    pairs.sort_by(|((old_a, new_a), a), ((old_b, new_b), b)| {
        b.cmp(a)
            .then(old.file(*old_a).path.cmp(&old.file(*old_b).path))
            .then(new.file(*new_a).path.cmp(&new.file(*new_b).path))
    });

    for ((old_file, new_file), count) in pairs {
        if result.contains_key(&old_file) || used_new.contains(&new_file) {
            continue;
        }
        let old_count = top_level_count(old, old_file);
        let new_count = top_level_count(new, new_file);
        if count != old_count || count != new_count {
            continue;
        }
        result.insert(old_file, new_file);
        used_new.insert(new_file);
    }

    result
}

fn top_level_count(forest: &SourceForest, file: FileId) -> u32 {
    forest.children(forest.root(file)).count() as u32
}
