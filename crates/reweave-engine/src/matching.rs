//! Global primary correspondence: candidate retrieval, scoring and assignment.

mod assignment;
mod members;
mod retrieval;
mod roots;
mod scoring;

use std::collections::{BTreeMap, BTreeSet};

use assignment::assign_components;
use members::{refine_members, relocate_members};
use retrieval::{Indexes, gather};
use reweave_model::{
    Alternative, Diagnostic, EntityId, EntityMatch, FileId, MatchEvidence, MatchId, MatchState,
    SourceForest,
};
use roots::{match_roots, stable_entity_pairs};
use scoring::{margins, score_pair};

use crate::features::FeatureSet;

/// Acceptance policy and retrieval budget for two-tree review.
#[derive(Debug, Clone)]
pub struct MatchOptions {
    /// Accept only strong correspondences.
    pub strict: bool,
    /// Score below which a candidate is not even considered.
    pub min_edge_score: f32,
    /// Utility threshold: score minus this value is the edge reward.
    pub acceptance_threshold: f32,
    /// Retained candidates per entity and direction.
    pub max_candidates: usize,
}

impl Default for MatchOptions {
    fn default() -> Self {
        Self {
            strict: false,
            min_edge_score: 0.45,
            acceptance_threshold: 0.55,
            max_candidates: 48,
        }
    }
}

/// Accepted pairs, competing candidates and search limitations.
#[derive(Debug, Default)]
pub struct Correspondence {
    /// One-to-one continuations sorted by old ID.
    pub matches: Vec<EntityMatch>,
    /// File pairs for residual alignment.
    pub root_matches: BTreeMap<FileId, FileId>,
    /// Other retrieved candidate edges.
    pub alternatives: Vec<Alternative>,
    /// Search limits and ambiguity counts.
    pub diagnostics: Vec<Diagnostic>,
}

#[derive(Debug, Clone)]
struct Edge {
    score: f32,
    evidence: MatchEvidence,
}

/// Find continuations across the entire inventory, independent of view filters.
pub fn correspond(
    old: &SourceForest,
    new: &SourceForest,
    options: &MatchOptions,
) -> Correspondence {
    let old_features = &FeatureSet::build(old);
    let new_features = &FeatureSet::build(new);
    // Byte-identical files at the same path are a documented stability
    // anchor. Locking their structural correspondence prevents duplicate
    // twins in unrelated files from stealing the continuation.
    let (stable_pairs, stable_failures) = stable_entity_pairs(old, new);
    let locked_old: BTreeSet<EntityId> = stable_pairs.keys().copied().collect();
    let locked_new: BTreeSet<EntityId> = stable_pairs.values().copied().collect();

    let old_indexes = Indexes::build(old_features, &locked_old);
    let new_indexes = Indexes::build(new_features, &locked_new);

    let mut edges: BTreeMap<(EntityId, EntityId), Edge> = BTreeMap::new();
    let mut retrieval_skipped = 0usize;
    for feature in old_features.iter() {
        if locked_old.contains(&feature.entity) {
            continue;
        }
        let candidates = gather(feature, &new_indexes, &mut retrieval_skipped);
        let mut scored: Vec<(EntityId, f32, MatchEvidence)> = candidates
            .into_iter()
            .filter_map(|new_id| {
                if locked_new.contains(&new_id) {
                    return None;
                }
                let other = new_features.get(new_id)?;
                let (score, evidence) = score_pair(feature, other, false)?;
                (score >= options.min_edge_score).then_some((new_id, score, evidence))
            })
            .collect();
        scored.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        if scored.len() > options.max_candidates {
            retrieval_skipped += 1;
        }
        scored.truncate(options.max_candidates);
        for (new_id, score, evidence) in scored {
            edges.insert((feature.entity, new_id), Edge { score, evidence });
        }
    }
    // Symmetric retrieval: a distinctive new entity can pull in an old one that
    // the old-to-new pass did not rank highly.
    for feature in new_features.iter() {
        if locked_new.contains(&feature.entity) {
            continue;
        }
        let candidates = gather(feature, &old_indexes, &mut retrieval_skipped);
        let mut scored: Vec<(EntityId, f32, MatchEvidence)> = candidates
            .into_iter()
            .filter_map(|old_id| {
                if locked_old.contains(&old_id) {
                    return None;
                }
                let other = old_features.get(old_id)?;
                if edges.contains_key(&(old_id, feature.entity)) {
                    return None;
                }
                let (score, evidence) = score_pair(other, feature, false)?;
                (score >= options.min_edge_score).then_some((old_id, score, evidence))
            })
            .collect();
        scored.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        if scored.len() > options.max_candidates {
            retrieval_skipped += 1;
        }
        scored.truncate(options.max_candidates);
        for (old_id, score, evidence) in scored {
            edges
                .entry((old_id, feature.entity))
                .or_insert(Edge { score, evidence });
        }
    }

    // Exact copies elsewhere need not displace a retained declaration.
    // Equal contenders within the same file still tie.
    for (&(a, b), edge) in &mut edges {
        if !edge.evidence.exact_core {
            continue;
        }
        let left = old.file_of(a);
        let right = new.file_of(b);
        if old.file(left).path == new.file(right).path
            && old.parent(a) == Some(old.root(left))
            && new.parent(b) == Some(new.root(right))
            && old.source(left, old.entity(a).extent.core)
                == new.source(right, new.entity(b).extent.core)
        {
            edge.score = 1.0;
            edge.evidence.reason = "identical declaration retained at the same path".into();
        }
    }
    let (mut assignment, large_components) =
        assign_components(&edges, options.acceptance_threshold);
    // A tied parent assignment cannot lend its identity to a member.
    let initial_margins = margins(&edges);
    assignment.retain(|pair| initial_margins[pair].is_none_or(|m| m > 0.005));
    assignment.extend(stable_pairs.iter().map(|(old, new)| (*old, *new)));
    refine_members(
        old,
        new,
        old_features,
        new_features,
        &mut assignment,
        &mut edges,
    );
    relocate_members(old_features, new_features, &mut assignment, &mut edges);
    let margins = margins(&edges);

    let mut matches = Vec::new();
    let mut ambiguous = initial_margins
        .values()
        .filter(|m| m.is_some_and(|v| v.abs() <= 0.005))
        .count();
    for (old_id, new_id) in assignment {
        if stable_pairs.get(&old_id) == Some(&new_id) {
            matches.push(EntityMatch {
                id: MatchId(0),
                old: old_id,
                new: new_id,
                score: 1.0,
                state: MatchState::Strong,
                evidence: MatchEvidence {
                    exact_core: true,
                    exact_full: true,
                    reason: "stable unchanged file".into(),
                    ..MatchEvidence::default()
                },
            });
            continue;
        }
        let Some(edge) = edges.get(&(old_id, new_id)) else {
            continue;
        };
        let margin = margins.get(&(old_id, new_id)).copied().flatten();
        let exact = edge.evidence.exact_core || edge.evidence.exact_full;
        let is_ambiguous = margin.is_some_and(|margin| margin <= 0.005);
        let state = if is_ambiguous {
            MatchState::Ambiguous
        } else if exact || (edge.score >= 0.66 && margin.is_none_or(|margin| margin >= 0.02)) {
            MatchState::Strong
        } else {
            MatchState::Tentative
        };
        if state == MatchState::Ambiguous || (options.strict && state != MatchState::Strong) {
            ambiguous += 1;
            continue;
        }
        let mut evidence = edge.evidence.clone();
        evidence.margin = margin;
        matches.push(EntityMatch {
            id: MatchId(0),
            old: old_id,
            new: new_id,
            score: edge.score,
            state,
            evidence,
        });
    }
    matches.sort_by_key(|entry| entry.old);
    for (index, entry) in matches.iter_mut().enumerate() {
        entry.id = MatchId(index as u32);
    }

    let root_matches = match_roots(old, new, &matches);

    let mut diagnostics = Vec::new();
    if !stable_pairs.is_empty() {
        diagnostics.push(Diagnostic::info(
            format!(
                "locked {} entities in byte-identical files",
                stable_pairs.len()
            ),
            None,
            None,
        ));
    }
    if stable_failures > 0 {
        diagnostics.push(Diagnostic::warning(
            format!("{stable_failures} byte-identical files had structurally divergent extraction"),
            None,
            None,
        ));
    }
    if retrieval_skipped > 0 {
        diagnostics.push(Diagnostic::info(
            format!(
                "candidate retrieval skipped over-broad feature buckets or exceeded the candidate limit for {retrieval_skipped} entities"
            ),
            None,
            None,
        ));
    }
    if large_components > 0 {
        diagnostics.push(Diagnostic::info(
            format!(
                "{large_components} oversized candidate components used bounded greedy assignment"
            ),
            None,
            None,
        ));
    }
    if ambiguous > 0 {
        diagnostics.push(Diagnostic::info(
            format!(
                "{ambiguous} candidate correspondences were ambiguous or below the strict acceptance policy"
            ),
            None,
            None,
        ));
    }
    let accepted: BTreeSet<_> = matches.iter().map(|m| (m.old, m.new)).collect();
    let alternatives = edges
        .into_iter()
        .filter(|(pair, _)| !accepted.contains(pair))
        .map(|((old, new), edge)| {
            let mut evidence = edge.evidence;
            evidence.margin = margins[&(old, new)];
            Alternative {
                old,
                new,
                score: edge.score,
                evidence,
            }
        })
        .collect();
    Correspondence {
        alternatives,
        matches,
        root_matches,
        diagnostics,
    }
}
