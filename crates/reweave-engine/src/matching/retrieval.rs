//! Retrieve candidates from sparse feature postings.

use std::collections::{BTreeSet, HashMap};

use reweave_model::{EntityCategory, EntityId};

use crate::features::{Feature, FeatureSet};

const MAX_BUCKET_POSTINGS: usize = 64;
const MAX_RETRIEVED_SHINGLES: usize = 4;
pub(super) struct Indexes {
    exact: HashMap<[u8; 32], Vec<EntityId>>,
    header: HashMap<u64, Vec<EntityId>>,
    names: HashMap<(EntityCategory, u64), Vec<EntityId>>,
    owners: HashMap<(EntityCategory, u64), Vec<EntityId>>,
    shingles: HashMap<u64, Vec<EntityId>>,
    child_shingles: HashMap<u64, Vec<EntityId>>,
}

impl Indexes {
    pub(super) fn build(features: &FeatureSet, locked: &BTreeSet<EntityId>) -> Self {
        let mut indexes = Self {
            exact: HashMap::new(),
            header: HashMap::new(),
            names: HashMap::new(),
            owners: HashMap::new(),
            shingles: HashMap::new(),
            child_shingles: HashMap::new(),
        };
        for feature in features.iter() {
            if locked.contains(&feature.entity) {
                continue;
            }
            indexes
                .exact
                .entry(feature.core_hash)
                .or_default()
                .push(feature.entity);
            if feature.full_hash != feature.core_hash {
                indexes
                    .exact
                    .entry(feature.full_hash)
                    .or_default()
                    .push(feature.entity);
            }
            indexes
                .header
                .entry(feature.header_hash)
                .or_default()
                .push(feature.entity);
            if let Some(name_hash) = feature.name_hash {
                indexes
                    .names
                    .entry((feature.category, name_hash))
                    .or_default()
                    .push(feature.entity);
            }
            if let Some(owner) = &feature.owner {
                indexes
                    .owners
                    .entry((feature.category, fnv(owner.as_bytes())))
                    .or_default()
                    .push(feature.entity);
            }
            for (shingle, _) in &feature.body.entries {
                indexes
                    .shingles
                    .entry(*shingle)
                    .or_default()
                    .push(feature.entity);
            }
            for (shingle, _) in &feature.children.entries {
                indexes
                    .child_shingles
                    .entry(*shingle)
                    .or_default()
                    .push(feature.entity);
            }
        }
        indexes
    }

    fn rarest(&self, entries: &[(u64, u32)], index: &HashMap<u64, Vec<EntityId>>) -> Vec<u64> {
        let mut selected: Vec<(usize, u64)> = entries
            .iter()
            .map(|(shingle, _)| (index.get(shingle).map_or(usize::MAX, Vec::len), *shingle))
            .filter(|(postings, _)| *postings >= 1 && *postings <= MAX_BUCKET_POSTINGS)
            .collect();
        selected.sort_unstable();
        selected
            .into_iter()
            .take(MAX_RETRIEVED_SHINGLES)
            .map(|(_, shingle)| shingle)
            .collect()
    }
}

fn fnv(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x1000_0000_01b3);
    }
    hash
}
pub(super) fn gather(
    feature: &Feature,
    indexes: &Indexes,
    skipped_entities: &mut usize,
) -> BTreeSet<EntityId> {
    let mut candidates = BTreeSet::new();
    let mut skipped = false;
    extend_bucket(
        &mut candidates,
        indexes.exact.get(&feature.core_hash),
        &mut skipped,
    );
    extend_bucket(
        &mut candidates,
        indexes.exact.get(&feature.full_hash),
        &mut skipped,
    );
    extend_bucket(
        &mut candidates,
        indexes.header.get(&feature.header_hash),
        &mut skipped,
    );
    if let Some(name_hash) = feature.name_hash {
        extend_bucket(
            &mut candidates,
            indexes.names.get(&(feature.category, name_hash)),
            &mut skipped,
        );
    }
    if let Some(owner) = &feature.owner {
        extend_bucket(
            &mut candidates,
            indexes
                .owners
                .get(&(feature.category, fnv(owner.as_bytes()))),
            &mut skipped,
        );
    }
    for shingle in indexes.rarest(&feature.body.entries, &indexes.shingles) {
        extend_bucket(
            &mut candidates,
            indexes.shingles.get(&shingle),
            &mut skipped,
        );
    }
    for shingle in indexes.rarest(&feature.children.entries, &indexes.child_shingles) {
        extend_bucket(
            &mut candidates,
            indexes.child_shingles.get(&shingle),
            &mut skipped,
        );
    }
    if skipped {
        *skipped_entities += 1;
    }
    candidates
}

/// Over-broad feature buckets are common boilerplate signatures shared by
/// thousands of declarations. They cannot identify a unique continuation, so
/// retrieval skips them instead of expanding every pair.
fn extend_bucket(
    candidates: &mut BTreeSet<EntityId>,
    postings: Option<&Vec<EntityId>>,
    skipped: &mut bool,
) {
    let Some(postings) = postings else {
        return;
    };
    if postings.len() > MAX_BUCKET_POSTINGS {
        *skipped = true;
        return;
    }
    candidates.extend(postings.iter().copied());
}
