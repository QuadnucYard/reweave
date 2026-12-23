//! Score compatible pairs and estimate margins at both endpoints.

use std::collections::{BTreeMap, HashMap};

use reweave_model::{EntityCategory, EntityId, MatchEvidence, MatchRole};

use super::Edge;
use crate::features::Feature;

fn compatible(a: &Feature, b: &Feature, relaxed_parent: bool) -> bool {
    if a.category != b.category || a.role != b.role || a.extension != b.extension {
        return false;
    }
    a.syntax == b.syntax && (relaxed_parent || a.role != MatchRole::ParentLocal)
}

#[derive(Debug, Clone, Copy)]
struct Weights {
    body: f32,
    header: f32,
    name: f32,
    context: f32,
}

fn weights(category: EntityCategory) -> Weights {
    match category {
        EntityCategory::Callable => Weights {
            body: 0.50,
            header: 0.20,
            name: 0.15,
            context: 0.15,
        },
        EntityCategory::Type => Weights {
            body: 0.15,
            header: 0.10,
            name: 0.20,
            context: 0.55,
        },
        EntityCategory::Container => Weights {
            body: 0.10,
            header: 0.15,
            name: 0.10,
            context: 0.65,
        },
        EntityCategory::Member => Weights {
            body: 0.30,
            header: 0.10,
            name: 0.25,
            context: 0.35,
        },
        EntityCategory::Import => Weights {
            body: 0.50,
            header: 0.30,
            name: 0.20,
            context: 0.00,
        },
        EntityCategory::Binding | EntityCategory::Macro | EntityCategory::Other => Weights {
            body: 0.50,
            header: 0.20,
            name: 0.20,
            context: 0.10,
        },
    }
}

pub(super) fn score_pair(
    a: &Feature,
    b: &Feature,
    relaxed_parent: bool,
) -> Option<(f32, MatchEvidence)> {
    if !compatible(a, b, relaxed_parent) {
        return None;
    }
    let body = a.body.symmetric_similarity(&b.body);
    let header = a.header.symmetric_similarity(&b.header);
    let name = match (&a.name, &b.name) {
        (Some(left), Some(right)) => Some(if left == right { 1.0 } else { 0.0 }),
        _ => None,
    };
    let context = a.children.symmetric_similarity(&b.children);

    let weights = weights(a.category);
    let mut weight_sum = 0.0;
    let mut score_sum = 0.0;
    let mut available = 0u32;
    for (similarity, weight) in [
        (body, weights.body),
        (header, weights.header),
        (name, weights.name),
        (context, weights.context),
    ] {
        if let Some(similarity) = similarity {
            weight_sum += weight;
            score_sum += weight * similarity;
            available += 1;
        }
    }
    if weight_sum <= 0.2 || available == 0 {
        return None;
    }
    let mut score = (score_sum / weight_sum).min(0.96);
    let exact_core = a.core_hash == b.core_hash;
    let exact_full = a.full_hash == b.full_hash;
    if exact_core {
        score = score.max(0.98);
    }
    if exact_full {
        score = score.max(0.99);
    }

    if !exact_core && !exact_full {
        if name.is_some_and(|value| value >= 1.0)
            && header.is_some_and(|value| value >= 0.6)
            && body.is_some_and(|value| value >= 0.05)
        {
            score = score.max(0.60);
        }
        if available == 1 && name.is_some() {
            return None;
        }
        if body.unwrap_or(0.0) < 0.15
            && context.unwrap_or(0.0) < 0.15
            && header.unwrap_or(0.0) < 0.30
        {
            return None;
        }
    }

    let reason = if exact_full {
        "byte-identical source"
    } else if exact_core {
        "identical core source"
    } else if context.is_some_and(|value| value >= 0.6) {
        "structural members agree"
    } else if body.is_some_and(|value| value >= 0.6) {
        "similar implementation body"
    } else if header.is_some_and(|value| value >= 0.6) {
        "similar declaration header"
    } else {
        "combined feature similarity"
    };

    Some((
        score,
        MatchEvidence {
            exact_core,
            exact_full,
            body_similarity: body,
            header_similarity: header,
            name_similarity: name,
            context_similarity: context,
            margin: None,
            reason: reason.into(),
        },
    ))
}

/// Best competing candidate score per matched edge.
pub(super) fn margins(
    edges: &BTreeMap<(EntityId, EntityId), Edge>,
) -> HashMap<(EntityId, EntityId), Option<f32>> {
    #[derive(Default, Clone, Copy)]
    struct Top {
        best: f32,
        best_id: Option<EntityId>,
        second: f32,
    }
    let mut by_old: HashMap<EntityId, Top> = HashMap::new();
    let mut by_new: HashMap<EntityId, Top> = HashMap::new();
    for ((old_id, new_id), edge) in edges {
        let entry = by_old.entry(*old_id).or_insert(Top {
            best: f32::MIN,
            best_id: None,
            second: f32::MIN,
        });
        if edge.score > entry.best {
            entry.second = entry.best;
            entry.best = edge.score;
            entry.best_id = Some(*new_id);
        } else if edge.score > entry.second {
            entry.second = edge.score;
        }
        let entry = by_new.entry(*new_id).or_insert(Top {
            best: f32::MIN,
            best_id: None,
            second: f32::MIN,
        });
        if edge.score > entry.best {
            entry.second = entry.best;
            entry.best = edge.score;
            entry.best_id = Some(*old_id);
        } else if edge.score > entry.second {
            entry.second = edge.score;
        }
    }

    let mut result = HashMap::new();
    for ((old_id, new_id), edge) in edges {
        let top_old = by_old.get(old_id).copied().unwrap_or_default();
        let top_new = by_new.get(new_id).copied().unwrap_or_default();
        let other_old = if top_old.best_id == Some(*new_id) {
            top_old.second
        } else {
            top_old.best
        };
        let other_new = if top_new.best_id == Some(*old_id) {
            top_new.second
        } else {
            top_new.best
        };
        let mut margin: Option<f32> = None;
        for other in [other_old, other_new] {
            if other > f32::MIN {
                let delta = edge.score - other;
                margin = Some(margin.map_or(delta, |current: f32| current.min(delta)));
            }
        }
        result.insert((*old_id, *new_id), margin);
    }
    result
}
