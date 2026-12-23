//! Summarize placements without assigning a second owner to any edit.

use std::collections::BTreeMap;

use reweave_model::{Contribution, Distribution, EntityId, EntityMatch, MatchState, SourceForest};

type Groups = BTreeMap<EntityId, BTreeMap<EntityId, Contribution>>;

pub(super) fn group(
    old: &SourceForest,
    new: &SourceForest,
    matches: &[EntityMatch],
) -> (Vec<Distribution>, Vec<Distribution>) {
    let parents: BTreeMap<_, _> = matches.iter().map(|m| (m.old, m.new)).collect();
    let mut forward = Groups::new();
    let mut reverse = Groups::new();
    for pair in matches {
        let (Some(a), Some(b)) = (old.parent(pair.old), new.parent(pair.new)) else {
            continue;
        };
        let same_parent = parents.get(&a) == Some(&b);
        let left_file = old.file_of(a);
        let right_file = new.file_of(b);
        let left = old.root(left_file);
        let right = new.root(right_file);
        if a != left {
            record(&mut forward, a, b, pair, same_parent);
        }
        if b != right {
            record(&mut reverse, b, a, pair, same_parent);
        }
        // Children of a continuing parent already travel with its subtree.
        // Children leaving an old wrapper have independent file destinations.
        if !same_parent {
            let retained = old.file(left_file).path == new.file(right_file).path;
            record(&mut forward, left, right, pair, retained);
            record(&mut reverse, right, left, pair, retained);
        }
    }
    (summarize(forward), summarize(reverse))
}

fn record(
    groups: &mut Groups,
    origin: EntityId,
    parent: EntityId,
    pair: &EntityMatch,
    retained: bool,
) {
    let contribution = groups
        .entry(origin)
        .or_default()
        .entry(parent)
        .or_insert_with(|| Contribution {
            parent,
            matches: Vec::new(),
            tentative: 0,
            retained,
        });
    contribution.matches.push(pair.id);
    contribution.tentative += usize::from(pair.state == MatchState::Tentative);
}

fn summarize(groups: Groups) -> Vec<Distribution> {
    groups
        .into_iter()
        .filter_map(|(parent, parts)| {
            // Tentative-only destinations cannot establish a split on their own.
            if parts.len() < 2
                || parts
                    .values()
                    .filter(|p| p.matches.len() > p.tentative)
                    .count()
                    < 2
            {
                return None;
            }
            let total = parts.values().map(|p| p.matches.len()).sum();
            Some(Distribution {
                parent,
                total,
                groups: parts.into_values().collect(),
            })
        })
        .collect()
}
