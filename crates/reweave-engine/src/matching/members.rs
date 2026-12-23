//! Refine parent-local members and independently relocated fields.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use reweave_model::{EntityCategory, EntityId, MatchEvidence, MatchRole, SourceForest};
use reweave_parse::profile::allows_relocation;

use super::{Edge, scoring::score_pair};
use crate::features::{Feature, FeatureSet};

/// After the primary assignment, continuing containers can establish member
/// correspondence even when the container itself was renamed. Members remain
/// parent-local, but a matched parent pair supplies the required context.
pub(super) fn refine_members(
    old: &SourceForest,
    new: &SourceForest,
    old_features: &FeatureSet,
    new_features: &FeatureSet,
    assignment: &mut Vec<(EntityId, EntityId)>,
    edges: &mut BTreeMap<(EntityId, EntityId), Edge>,
) {
    let mut used_old: BTreeSet<EntityId> = assignment.iter().map(|(old, _)| *old).collect();
    let mut used_new: BTreeSet<EntityId> = assignment.iter().map(|(_, new)| *new).collect();
    let mut parent_pairs = assignment.clone();
    // Same-path roots are already a reliable correspondence and are needed to
    // refine unnamed parent-local children such as import blocks.
    for old_file in old.files() {
        if let Some(new_file) = new.file_by_path(&old_file.path) {
            let old_file_id = old
                .file_by_path(&old_file.path)
                .expect("file path resolved");
            parent_pairs.push((old.root(old_file_id), new.root(new_file)));
        }
    }

    while let Some((old_parent, new_parent)) = parent_pairs.pop() {
        let old_children: Vec<EntityId> = old
            .children(old_parent)
            .filter(|child| {
                !used_old.contains(child)
                    && old_features
                        .get(*child)
                        .is_some_and(|feature| feature.role == MatchRole::ParentLocal)
            })
            .collect();
        let new_children: Vec<EntityId> = new
            .children(new_parent)
            .filter(|child| {
                !used_new.contains(child)
                    && new_features
                        .get(*child)
                        .is_some_and(|feature| feature.role == MatchRole::ParentLocal)
            })
            .collect();

        for old_child in &old_children {
            let Some(old_feature) = old_features.get(*old_child) else {
                continue;
            };
            let Some(name) = old_feature.name.as_deref() else {
                continue;
            };
            if old_children
                .iter()
                .filter_map(|id| old_features.get(*id))
                .filter(|f| f.name.as_deref() == Some(name) && f.syntax == old_feature.syntax)
                .count()
                != 1
            {
                continue;
            }
            let candidates: Vec<EntityId> = new_children
                .iter()
                .copied()
                .filter(|new_child| {
                    new_features.get(*new_child).is_some_and(|new_feature| {
                        new_feature.name.as_deref() == Some(name)
                            && new_feature.category == old_feature.category
                            && new_feature.role == old_feature.role
                    })
                })
                .collect();
            let [new_child] = candidates.as_slice() else {
                continue;
            };
            let Some(new_feature) = new_features.get(*new_child) else {
                continue;
            };
            let Some((score, evidence)) = score_pair(old_feature, new_feature, true) else {
                continue;
            };
            // A unique import source within a matched parent is a strong
            // identity even when the declaration body changed shape.
            if score < 0.6 && old_feature.category != EntityCategory::Import {
                continue;
            }
            edges
                .entry((*old_child, *new_child))
                .or_insert(Edge { score, evidence });
            if used_new.contains(new_child) {
                continue;
            }
            parent_pairs.push((*old_child, *new_child));
            assignment.push((*old_child, *new_child));
            used_old.insert(*old_child);
            used_new.insert(*new_child);
        }

        // Import blocks are unnamed parent-local entities. Match them by
        // block-body similarity within the already-corresponding parents.
        let old_imports: Vec<EntityId> = old_children
            .iter()
            .copied()
            .filter(|child| {
                old_features
                    .get(*child)
                    .is_some_and(|feature| feature.category == EntityCategory::Import)
            })
            .collect();
        let new_imports: Vec<EntityId> = new_children
            .iter()
            .copied()
            .filter(|child| {
                new_features
                    .get(*child)
                    .is_some_and(|feature| feature.category == EntityCategory::Import)
            })
            .collect();
        let single_block = old_imports.len() == 1 && new_imports.len() == 1;
        let mut import_candidates = Vec::new();
        for old_import in old_imports {
            if used_old.contains(&old_import) {
                continue;
            }
            let Some(old_feature) = old_features.get(old_import) else {
                continue;
            };
            for new_import in &new_imports {
                if used_new.contains(new_import) {
                    continue;
                }
                let Some(new_feature) = new_features.get(*new_import) else {
                    continue;
                };
                let Some((score, evidence)) = score_pair(old_feature, new_feature, true) else {
                    continue;
                };
                // A single import block per parent is a positional identity;
                // even a large rewrite should continue as one item. Multiple
                // blocks need stronger content evidence.
                if single_block || score >= 0.55 {
                    import_candidates.push((score, old_import, *new_import, evidence));
                }
            }
        }
        import_candidates
            .sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
        for (score, old_import, new_import, evidence) in import_candidates {
            if used_old.contains(&old_import) || used_new.contains(&new_import) {
                continue;
            }
            edges
                .entry((old_import, new_import))
                .or_insert(Edge { score, evidence });
            assignment.push((old_import, new_import));
            used_old.insert(old_import);
            used_new.insert(new_import);
        }
    }
}

/// Detect members extracted into a different container. Parent-local matching
/// is normally restricted to a corresponding parent pair; this pass considers
/// leftover members globally when their declaration identity is strong enough.
/// It is deliberately conservative: a unique name/declaration pair is required.
pub(super) fn relocate_members(
    old_features: &FeatureSet,
    new_features: &FeatureSet,
    assignment: &mut Vec<(EntityId, EntityId)>,
    edges: &mut BTreeMap<(EntityId, EntityId), Edge>,
) {
    let mut used_old: BTreeSet<EntityId> = assignment.iter().map(|(old, _)| *old).collect();
    let mut used_new: BTreeSet<EntityId> = assignment.iter().map(|(_, new)| *new).collect();
    let parent_map: HashMap<EntityId, EntityId> = assignment.iter().copied().collect();

    let mut old_counts = BTreeMap::new();
    for feature in old_features
        .iter()
        .filter(|f| allows_relocation(&f.syntax) && !used_old.contains(&f.entity))
    {
        *old_counts.entry(feature.name_hash).or_insert(0) += 1;
    }
    let mut new_members: HashMap<u64, Vec<&Feature>> = HashMap::new();
    for feature in new_features.iter().filter(|feature| {
        allows_relocation(&feature.syntax) && feature.role == MatchRole::ParentLocal
    }) {
        if used_new.contains(&feature.entity) {
            continue;
        }
        if let Some(name_hash) = feature.name_hash {
            new_members.entry(name_hash).or_default().push(feature);
        }
    }

    for old_feature in old_features.iter().filter(|feature| {
        allows_relocation(&feature.syntax) && feature.role == MatchRole::ParentLocal
    }) {
        if used_old.contains(&old_feature.entity) {
            continue;
        }
        let Some(name_hash) = old_feature.name_hash else {
            continue;
        };
        if old_counts.get(&Some(name_hash)) != Some(&1) {
            continue;
        }
        let Some(candidates) = new_members.get(&name_hash) else {
            continue;
        };

        let mut scored: Vec<(f32, EntityId, MatchEvidence)> = Vec::new();
        for new_feature in candidates {
            if used_new.contains(&new_feature.entity)
                || new_feature.name != old_feature.name
                || new_feature.category != old_feature.category
                || new_feature.role != old_feature.role
            {
                continue;
            }
            // Members under an already-corresponding parent should be handled
            // by parent-local refinement, not by global relocation.
            if let (Some(old_parent), Some(new_parent)) = (old_feature.parent, new_feature.parent)
                && parent_map.get(&old_parent) == Some(&new_parent)
            {
                continue;
            }
            let Some((score, evidence)) = score_pair(old_feature, new_feature, true) else {
                continue;
            };
            let exact = evidence.exact_core || evidence.exact_full;
            let header = evidence.header_similarity.unwrap_or(0.0);
            if (!exact && header < 0.60) || score < 0.70 {
                continue;
            }
            scored.push((score, new_feature.entity, evidence));
        }
        scored.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let Some((score, new_id, evidence)) = scored.pop() else {
            continue;
        };
        if let Some((second_score, _, _)) = scored.last()
            && score - *second_score < 0.02
        {
            continue;
        }
        edges
            .entry((old_feature.entity, new_id))
            .or_insert(Edge { score, evidence });
        assignment.push((old_feature.entity, new_id));
        used_old.insert(old_feature.entity);
        used_new.insert(new_id);
    }
}
