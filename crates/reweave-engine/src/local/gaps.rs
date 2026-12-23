//! Align only directly owned regions between child placements.

use std::collections::BTreeMap;

use reweave_model::{ByteRange, ComparisonOwner, EntityId, EntityMatch, MatchId, SourceForest};

use super::Unit;
use crate::structural::longest_increasing_subsequence;

/// Above this many cells, container gap alignment switches to a linear
/// positional pairing. Coverage and exactness are unaffected; only the choice
/// of which residual gaps are compared together becomes coarser.
const MAX_GAP_DP_CELLS: usize = 1_000_000;

fn trim_excluded_prefix(
    gaps: Vec<Option<ByteRange>>,
    excluded: &[ByteRange],
) -> Vec<Option<ByteRange>> {
    let mut sorted = excluded.to_vec();
    sorted.sort_by_key(|range| range.start);
    gaps.into_iter()
        .map(|gap| {
            let mut gap = gap?;
            for range in &sorted {
                if range.start <= gap.start && range.end > gap.start {
                    gap.start = range.end;
                }
            }
            (gap.start < gap.end).then_some(gap)
        })
        .collect()
}

#[expect(
    clippy::too_many_arguments,
    reason = "keep old and new span inputs explicit"
)]
pub(super) fn compare_gaps(
    old: &SourceForest,
    new: &SourceForest,
    old_entity: EntityId,
    new_entity: EntityId,
    owner: ComparisonOwner,
    pairs: &BTreeMap<EntityId, &EntityMatch>,
    old_excluded: &[ByteRange],
    new_excluded: &[ByteRange],
    units: &mut Vec<Unit>,
    modified: &mut BTreeMap<MatchId, bool>,
    bounded_alignments: &mut usize,
) {
    let old_gaps = trim_excluded_prefix(old.inner_gaps(old_entity), old_excluded);
    let new_gaps = trim_excluded_prefix(new.inner_gaps(new_entity), new_excluded);
    let positions: BTreeMap<_, _> = new
        .children(new_entity)
        .enumerate()
        .map(|(i, id)| (id, i))
        .collect();
    let continuing: Vec<_> = old
        .children(old_entity)
        .enumerate()
        .filter_map(|(i, id)| {
            let j = *positions.get(&pairs.get(&id)?.new)?;
            Some((i, j))
        })
        .collect();
    let order: Vec<_> = continuing.iter().map(|&(_, j)| j as u32).collect();
    let anchors = longest_increasing_subsequence(&order);
    let bounded = old_gaps.len().saturating_mul(new_gaps.len()) > MAX_GAP_DP_CELLS;
    if bounded {
        *bounded_alignments += 1;
    }
    let (mut left, mut right) = (0, 0);
    for (a, b) in anchors
        .into_iter()
        .map(|i| continuing[i])
        .chain([(old_gaps.len() - 1, new_gaps.len() - 1)])
    {
        let before = &old_gaps[left..=a];
        let after = &new_gaps[right..=b];
        let alignment = align_gaps(before, after, bounded, |x, y| {
            old.source(old.file_of(old_entity), x) == new.source(new.file_of(new_entity), y)
        });
        for (i, j) in alignment {
            super::compare_region(
                old,
                new,
                old_entity,
                new_entity,
                owner,
                i.and_then(|n| before[n]),
                j.and_then(|n| after[n]),
                units,
                modified,
            );
        }
        (left, right) = (a + 1, b + 1);
    }
}

type GapPair = (Option<usize>, Option<usize>);

/// Sequence alignment of container gaps. Aligning a non-empty gap to a
/// non-empty gap is cheaper than deleting and reinserting it, because gap
/// position relative to continuing children is itself structural evidence.
fn align_gaps(
    old_gaps: &[Option<ByteRange>],
    new_gaps: &[Option<ByteRange>],
    bounded: bool,
    equal: impl Fn(ByteRange, ByteRange) -> bool,
) -> Vec<GapPair> {
    let n = old_gaps.len();
    let m = new_gaps.len();
    if bounded || n == 1 && m == 1 {
        let mut alignment = Vec::with_capacity(n + m);
        let common = n.min(m);
        for index in 0..common {
            alignment.push((Some(index), Some(index)));
        }
        for index in common..n {
            alignment.push((Some(index), None));
        }
        for index in common..m {
            alignment.push((None, Some(index)));
        }
        return alignment;
    }
    let mut dp = vec![vec![f32::INFINITY; m + 1]; n + 1];
    dp[0][0] = 0.0;
    for (i, row) in dp.iter_mut().enumerate() {
        row[0] = i as f32;
    }
    for (j, cell) in dp[0].iter_mut().enumerate() {
        *cell = j as f32;
    }
    for i in 1..=n {
        for j in 1..=m {
            let substitution = dp[i - 1][j - 1]
                + match (old_gaps[i - 1], new_gaps[j - 1]) {
                    (None, None) => 0.0,
                    (Some(left), Some(right)) if equal(left, right) => 0.0,
                    (Some(_), Some(_)) => 0.8,
                    _ => 1.0,
                };
            let deletion = dp[i - 1][j] + 1.0;
            let insertion = dp[i][j - 1] + 1.0;
            dp[i][j] = substitution.min(deletion).min(insertion);
        }
    }

    let mut alignment = Vec::new();
    let (mut i, mut j) = (n, m);
    while i > 0 || j > 0 {
        let current = dp[i][j];
        if i > 0
            && j > 0
            && current
                == dp[i - 1][j - 1]
                    + match (old_gaps[i - 1], new_gaps[j - 1]) {
                        (None, None) => 0.0,
                        (Some(left), Some(right)) if equal(left, right) => 0.0,
                        (Some(_), Some(_)) => 0.8,
                        _ => 1.0,
                    }
        {
            alignment.push((Some(i - 1), Some(j - 1)));
            i -= 1;
            j -= 1;
        } else if i > 0 && current == dp[i - 1][j] + 1.0 {
            alignment.push((Some(i - 1), None));
            i -= 1;
        } else if j > 0 && current == dp[i][j - 1] + 1.0 {
            alignment.push((None, Some(j - 1)));
            j -= 1;
        } else {
            break;
        }
    }
    alignment.reverse();
    alignment
}
