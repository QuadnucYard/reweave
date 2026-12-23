//! Solve independent sparse components with an unmatched option.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use reweave_model::EntityId;

use super::Edge;

const MAX_COMPONENT_NODES: usize = 512;
const MAX_COMPONENT_EDGES: usize = 20_000;
pub(super) fn assign_components(
    edges: &BTreeMap<(EntityId, EntityId), Edge>,
    threshold: f32,
) -> (Vec<(EntityId, EntityId)>, usize) {
    let mut old_neighbors: BTreeMap<EntityId, Vec<EntityId>> = BTreeMap::new();
    let mut new_neighbors: BTreeMap<EntityId, Vec<EntityId>> = BTreeMap::new();
    for ((old_id, new_id), edge) in edges {
        if edge.score <= threshold {
            continue;
        }
        old_neighbors.entry(*old_id).or_default().push(*new_id);
        new_neighbors.entry(*new_id).or_default().push(*old_id);
    }
    for neighbors in old_neighbors.values_mut() {
        neighbors.sort_unstable();
        neighbors.dedup();
    }
    for neighbors in new_neighbors.values_mut() {
        neighbors.sort_unstable();
        neighbors.dedup();
    }

    let mut visited_old: BTreeSet<EntityId> = BTreeSet::new();
    let mut visited_new: BTreeSet<EntityId> = BTreeSet::new();
    let mut assigned = Vec::new();
    let mut large_components = 0usize;

    let old_entities: Vec<EntityId> = old_neighbors.keys().copied().collect();
    for start in old_entities {
        if visited_old.contains(&start) {
            continue;
        }
        let mut component_old: BTreeSet<EntityId> = BTreeSet::new();
        let mut component_new: BTreeSet<EntityId> = BTreeSet::new();
        let mut queue = VecDeque::new();
        let mut component_edges = 0usize;
        queue.push_back(start);
        while let Some(old_id) = queue.pop_front() {
            if !component_old.insert(old_id) {
                continue;
            }
            if let Some(neighbors) = old_neighbors.get(&old_id) {
                component_edges += neighbors.len();
                for new_id in neighbors {
                    if component_new.insert(*new_id)
                        && !visited_new.contains(new_id)
                        && let Some(reverse) = new_neighbors.get(new_id)
                    {
                        for via_old in reverse {
                            if !component_old.contains(via_old) {
                                queue.push_back(*via_old);
                            }
                        }
                    }
                }
            }
        }
        visited_old.extend(component_old.iter().copied());
        visited_new.extend(component_new.iter().copied());
        if component_old.len() + component_new.len() > MAX_COMPONENT_NODES
            || component_edges > MAX_COMPONENT_EDGES
        {
            large_components += 1;
            assigned.extend(greedy_component(
                &component_old,
                &component_new,
                &old_neighbors,
                edges,
                threshold,
            ));
        } else {
            assigned.extend(solve_component(
                &component_old,
                &component_new,
                edges,
                threshold,
            ));
        }
    }
    assigned.sort_unstable();
    (assigned, large_components)
}

/// Deterministic bounded fallback for components too large for unit-capacity
/// min-cost flow. It may leave utility on the table, but never violates the
/// one-to-one constraint and keeps runtime predictable.
fn greedy_component(
    old_ids: &BTreeSet<EntityId>,
    new_ids: &BTreeSet<EntityId>,
    old_neighbors: &BTreeMap<EntityId, Vec<EntityId>>,
    edges: &BTreeMap<(EntityId, EntityId), Edge>,
    threshold: f32,
) -> Vec<(EntityId, EntityId)> {
    let mut candidates: Vec<(EntityId, EntityId, f32)> = Vec::new();
    for old_id in old_ids {
        let Some(neighbors) = old_neighbors.get(old_id) else {
            continue;
        };
        for new_id in neighbors {
            if !new_ids.contains(new_id) {
                continue;
            }
            if let Some(edge) = edges.get(&(*old_id, *new_id))
                && edge.score > threshold
            {
                candidates.push((*old_id, *new_id, edge.score));
            }
        }
    }
    candidates.sort_by(|a, b| b.2.total_cmp(&a.2).then(a.0.cmp(&b.0)).then(a.1.cmp(&b.1)));
    let mut used_old = BTreeSet::new();
    let mut used_new = BTreeSet::new();
    let mut assigned = Vec::new();
    for (old_id, new_id, _score) in candidates {
        if !used_new.contains(&new_id) && used_old.insert(old_id) {
            used_new.insert(new_id);
            assigned.push((old_id, new_id));
        }
    }
    assigned
}

/// Maximum-utility partial assignment over one sparse component, solved as a
/// unit-capacity min-cost flow with an unmatched alternative (cost zero).
fn solve_component(
    old_ids: &BTreeSet<EntityId>,
    new_ids: &BTreeSet<EntityId>,
    edges: &BTreeMap<(EntityId, EntityId), Edge>,
    threshold: f32,
) -> Vec<(EntityId, EntityId)> {
    let old: Vec<EntityId> = old_ids.iter().copied().collect();
    let new: Vec<EntityId> = new_ids.iter().copied().collect();
    if old.is_empty() || new.is_empty() {
        return Vec::new();
    }
    let n_old = old.len();
    let n_new = new.len();
    let source = 0usize;
    let sink = 1 + n_old + n_new;
    let node_count = sink + 1;
    let mut graph: Vec<Vec<FlowEdge>> = (0..node_count).map(|_| Vec::new()).collect();
    let mut candidates: Vec<(usize, usize, f32, i64)> = Vec::new();

    for (old_index, old_id) in old.iter().enumerate() {
        add_edge(&mut graph, source, 1 + old_index, 1, 0);
        for (new_index, new_id) in new.iter().enumerate() {
            let Some(edge) = edges.get(&(*old_id, *new_id)) else {
                continue;
            };
            if edge.score <= threshold {
                continue;
            }
            let utility = edge.score - threshold;
            let cost = -((utility as f64) * 1_000_000.0).round() as i64;
            add_edge(&mut graph, 1 + old_index, 1 + n_old + new_index, 1, cost);
            candidates.push((old_index, new_index, edge.score, cost));
        }
    }
    for new_index in 0..n_new {
        add_edge(&mut graph, 1 + n_old + new_index, sink, 1, 0);
    }

    min_cost_flow(&mut graph, source, sink, n_old.min(n_new));

    let mut selected = Vec::new();
    for (old_index, new_index, _score, cost) in candidates {
        let node = 1 + old_index;
        let target = 1 + n_old + new_index;
        let used = graph[node].iter().any(|edge| {
            edge.to == target && edge.original_capacity && edge.capacity == 0 && edge.cost == cost
        });
        if used {
            selected.push((old[old_index], new[new_index]));
        }
    }
    selected
}

#[derive(Debug, Clone)]
struct FlowEdge {
    to: usize,
    rev: usize,
    capacity: i32,
    cost: i64,
    original_capacity: bool,
}

fn add_edge(graph: &mut [Vec<FlowEdge>], from: usize, to: usize, capacity: i32, cost: i64) {
    let forward = graph[from].len();
    let backward = graph[to].len();
    graph[from].push(FlowEdge {
        to,
        rev: backward,
        capacity,
        cost,
        original_capacity: true,
    });
    graph[to].push(FlowEdge {
        to: from,
        rev: forward,
        capacity: 0,
        cost: -cost,
        original_capacity: false,
    });
}

fn min_cost_flow(graph: &mut [Vec<FlowEdge>], source: usize, sink: usize, max_flow: usize) {
    for _ in 0..max_flow {
        let node_count = graph.len();
        let mut distance = vec![i64::MAX; node_count];
        let mut in_queue = vec![false; node_count];
        let mut parent: Vec<Option<(usize, usize)>> = vec![None; node_count];
        let mut queue = VecDeque::new();
        distance[source] = 0;
        in_queue[source] = true;
        queue.push_back(source);

        while let Some(node) = queue.pop_front() {
            in_queue[node] = false;
            let node_distance = distance[node];
            if node_distance == i64::MAX {
                continue;
            }
            for (index, edge) in graph[node].iter().enumerate() {
                if edge.capacity <= 0 {
                    continue;
                }
                let next = edge.to;
                let candidate = node_distance.saturating_add(edge.cost);
                if candidate < distance[next] {
                    distance[next] = candidate;
                    parent[next] = Some((node, index));
                    if !in_queue[next] {
                        in_queue[next] = true;
                        queue.push_back(next);
                    }
                }
            }
        }

        if distance[sink] >= 0 || distance[sink] == i64::MAX {
            break;
        }
        let mut node = sink;
        while node != source {
            let Some((previous, index)) = parent[node] else {
                break;
            };
            graph[previous][index].capacity -= 1;
            let reverse = graph[previous][index].rev;
            graph[node][reverse].capacity += 1;
            node = previous;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_assignment_agrees_with_exhaustive_two_by_two_graphs() {
        for mut encoding in 0..256 {
            let mut weights = [0i32; 4];
            let mut edges = BTreeMap::new();
            for (i, w) in weights.iter_mut().enumerate() {
                *w = encoding % 4 - 1;
                encoding /= 4;
                edges.insert(
                    (EntityId(i as u32 / 2), EntityId(i as u32 % 2)),
                    Edge {
                        score: (*w + 1) as f32 / 4.,
                        evidence: Default::default(),
                    },
                );
            }
            let (assignment, fallbacks) = assign_components(&edges, 0.25);
            assert_eq!(fallbacks, 0);
            let value: i32 = assignment
                .iter()
                .map(|(a, b)| weights[(a.0 * 2 + b.0) as usize])
                .sum();
            let [a, b, c, d] = weights;
            assert_eq!(
                value,
                [0, a, b, c, d, a + d, b + c].into_iter().max().unwrap()
            );
        }
    }
}
