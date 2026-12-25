//! Matching features derived from exact source and significant tokens.
//!
//! Features are evidence for correspondence only. Canonical differencing
//! always uses original bytes.

use std::{cmp::Ordering, collections::BTreeMap};

use reweave_model::{
    ByteRange, Entity, EntityCategory, EntityId, FileId, MatchRole, SourceForest, TokenClass,
};

const MAX_SHINGLES_PER_ENTITY: usize = 4096;
const SHINGLE_SIZE: usize = 3;

/// A multiset of token-shingle hashes with multiplicities.
#[derive(Debug, Clone, Default)]
pub struct ShingleBag {
    pub entries: Vec<(u64, u32)>,
    pub total: u64,
}

impl ShingleBag {
    fn from_hashes(hashes: impl IntoIterator<Item = u64>) -> Self {
        let mut counts: BTreeMap<u64, u32> = BTreeMap::new();
        for hash in hashes {
            if counts.len() >= MAX_SHINGLES_PER_ENTITY && !counts.contains_key(&hash) {
                continue;
            }
            *counts.entry(hash).or_insert(0) += 1;
        }
        let mut entries: Vec<(u64, u32)> = counts.into_iter().collect();
        entries.sort_unstable_by_key(|(hash, _)| *hash);
        let total = entries.iter().map(|(_, count)| u64::from(*count)).sum();
        Self { entries, total }
    }

    /// Weighted multiset overlap.
    pub fn intersection(&self, other: &Self) -> u64 {
        let mut left = 0;
        let mut right = 0;
        let mut intersection = 0u64;
        while left < self.entries.len() && right < other.entries.len() {
            match self.entries[left].0.cmp(&other.entries[right].0) {
                Ordering::Less => left += 1,
                Ordering::Greater => right += 1,
                Ordering::Equal => {
                    intersection += u64::from(self.entries[left].1.min(other.entries[right].1));
                    left += 1;
                    right += 1;
                }
            }
        }
        intersection
    }

    /// Symmetric overlap `2I / (W_a + W_b)`, absent when either side is empty.
    pub fn symmetric_similarity(&self, other: &Self) -> Option<f32> {
        if self.total == 0 || other.total == 0 {
            return None;
        }
        let intersection = self.intersection(other);
        Some((2.0 * intersection as f32) / (self.total + other.total) as f32)
    }
}

/// All matching evidence for one non-root entity.
#[derive(Debug, Clone)]
pub struct Feature {
    pub entity: EntityId,
    pub category: EntityCategory,
    pub syntax: Box<str>,
    pub role: MatchRole,
    /// Language profile name, falling back to file extension for unparsed files.
    /// Entities from unrelated languages/dialects are never candidates for each other.
    pub dialect: Option<Box<str>>,
    /// Whether this parent-local member may relocate independently.
    pub relocatable: bool,
    pub name: Option<Box<str>>,
    pub name_hash: Option<u64>,
    pub core_hash: [u8; 32],
    pub full_hash: [u8; 32],
    pub header_hash: u64,
    pub header: ShingleBag,
    pub body: ShingleBag,
    pub children: ShingleBag,
    pub parent: Option<EntityId>,
    pub owner: Option<Box<str>>,
}

impl Feature {
    fn from_entity(forest: &SourceForest, entity: &Entity, id: EntityId) -> Self {
        let file = forest.file_of(id);
        let bytes = &forest.file(file).bytes;
        let core = &bytes[entity.extent.core.as_usize()];
        let full = &bytes[entity.extent.full.as_usize()];

        let header_range = entity.extent.header.unwrap_or(entity.extent.core);
        let body_range = entity.extent.body.unwrap_or(entity.extent.core);

        let header_tokens = significant_tokens(forest, file, header_range);
        let body_tokens = significant_tokens(forest, file, body_range);

        let header_hashes: Vec<u64> = header_tokens
            .iter()
            .filter(|token| {
                !entity
                    .name_span
                    .is_some_and(|span| span.contains_range(token.range))
            })
            .map(|token| token_hash(token.class, token.text))
            .collect();
        let header_hash = ordered_hash(&header_hashes);

        let body_hashes: Vec<u64> = body_tokens
            .iter()
            .map(|token| token_hash(token.class, token.text))
            .collect();

        let parent = entity.parent;

        Self {
            entity: id,
            category: entity.category,
            syntax: entity.syntax_kind.clone(),
            role: entity.role,
            dialect: forest
                .file_syntax(file)
                .map(|syntax| syntax.language.clone())
                .or_else(|| forest.file(file).path.extension().map(Into::into)),
            relocatable: forest.allows_relocation(id),
            name: entity.name.clone(),
            name_hash: entity
                .name
                .as_deref()
                .map(|name| hash_bytes(name.as_bytes())),
            core_hash: *blake3::hash(core).as_bytes(),
            full_hash: *blake3::hash(full).as_bytes(),
            header_hash,
            header: ShingleBag::from_hashes(shingle_hashes(&header_hashes)),
            body: ShingleBag::from_hashes(shingle_hashes(&body_hashes)),
            children: ShingleBag::default(),
            parent,
            owner: entity.owner.clone(),
        }
    }
}

struct SignificantToken<'a> {
    range: ByteRange,
    class: TokenClass,
    text: &'a [u8],
}

fn significant_tokens<'a>(
    forest: &'a SourceForest,
    file: FileId,
    range: ByteRange,
) -> Vec<SignificantToken<'a>> {
    let tokens = forest.tokens(file);
    let start = tokens.partition_point(|token| token.range.end <= range.start);
    let mut out = Vec::new();
    for token in &tokens[start..] {
        if token.range.start >= range.end {
            break;
        }
        if matches!(
            token.class,
            TokenClass::Comment | TokenClass::MacroWhitespace
        ) {
            continue;
        }
        if token.range.start < range.start || token.range.end > range.end {
            continue;
        }
        out.push(SignificantToken {
            range: token.range,
            class: token.class,
            text: forest.source(file, token.range),
        });
    }
    out
}

fn shingle_hashes(hashes: &[u64]) -> Vec<u64> {
    if hashes.is_empty() {
        return Vec::new();
    }
    if hashes.len() < SHINGLE_SIZE {
        return vec![ordered_hash(hashes)];
    }
    hashes
        .windows(SHINGLE_SIZE)
        .map(|window| {
            let mut value = ordered_hash(window);
            value ^= (window.len() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
            value
        })
        .collect()
}

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x1000_0000_01b3;

fn mix(state: &mut u64, value: u64) {
    *state ^= value;
    *state = state.wrapping_mul(FNV_PRIME);
}

fn hash_bytes(bytes: &[u8]) -> u64 {
    let mut hash = FNV_OFFSET;
    for byte in bytes {
        mix(&mut hash, u64::from(*byte));
    }
    hash
}

fn token_hash(class: TokenClass, text: &[u8]) -> u64 {
    let tag = match class {
        TokenClass::Identifier => 1,
        TokenClass::Literal => 2,
        TokenClass::Comment => 3,
        TokenClass::Keyword => 4,
        TokenClass::Punct => 5,
        TokenClass::Other => 6,
        TokenClass::MacroWhitespace => 7,
    };
    let mut hash = FNV_OFFSET;
    mix(&mut hash, tag);
    for byte in text {
        mix(&mut hash, u64::from(*byte));
    }
    hash
}

fn ordered_hash(hashes: &[u64]) -> u64 {
    let mut hash = FNV_OFFSET;
    mix(&mut hash, hashes.len() as u64);
    for value in hashes {
        mix(&mut hash, *value);
    }
    hash
}

/// Features for every non-root entity, indexed by `EntityId`.
#[derive(Debug)]
pub struct FeatureSet {
    features: Vec<Option<Feature>>,
}

impl FeatureSet {
    pub fn build(forest: &SourceForest) -> Self {
        let mut features: Vec<Option<Feature>> = Vec::with_capacity(forest.entity_count());
        for index in 0..forest.entity_count() {
            let id = EntityId(index as u32);
            let entity = forest.entity(id);
            if entity.is_root() {
                features.push(None);
            } else {
                features.push(Some(Feature::from_entity(forest, entity, id)));
            }
        }

        // Second pass: direct-child identity bags. Children are already built.
        for index in 0..forest.entity_count() {
            let id = EntityId(index as u32);
            if features[index].is_none() {
                continue;
            }
            let mut keys = Vec::new();
            for child in forest.children(id) {
                let child_entity = forest.entity(child);
                let key = match child_entity.name.as_deref() {
                    Some(name) => {
                        let mut hash = FNV_OFFSET;
                        mix(&mut hash, category_tag(child_entity.category));
                        for byte in name.as_bytes() {
                            mix(&mut hash, u64::from(*byte));
                        }
                        hash
                    }
                    None => {
                        let child_index = child.0 as usize;
                        match features.get(child_index).and_then(Option::as_ref) {
                            Some(feature) => {
                                u64::from_le_bytes(feature.core_hash[..8].try_into().unwrap())
                            }
                            None => 0,
                        }
                    }
                };
                keys.push(key);
            }
            if let Some(feature) = features[index].as_mut() {
                feature.children = ShingleBag::from_hashes(keys);
            }
        }

        Self { features }
    }

    pub fn get(&self, entity: EntityId) -> Option<&Feature> {
        self.features
            .get(entity.0 as usize)
            .and_then(Option::as_ref)
    }

    pub fn iter(&self) -> impl Iterator<Item = &Feature> {
        self.features.iter().filter_map(Option::as_ref)
    }
}

fn category_tag(category: EntityCategory) -> u64 {
    match category {
        EntityCategory::Callable => 11,
        EntityCategory::Type => 12,
        EntityCategory::Container => 13,
        EntityCategory::Binding => 14,
        EntityCategory::Member => 15,
        EntityCategory::Import => 16,
        EntityCategory::Macro => 17,
        EntityCategory::Other => 18,
    }
}
