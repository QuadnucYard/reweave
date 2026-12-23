//! Snapshot-local identifiers and exact source ranges.
//!
//! All source positions are byte offsets into the original, unmodified file
//! content. Ranges are half-open: `[start, end)`.

use std::ops::Range;

use serde::{Deserialize, Serialize};

/// Identifies a file within exactly one snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct FileId(pub u32);

/// Identifies an entity (or the synthetic file root) within one snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct EntityId(pub u32);

/// Identifies an accepted primary correspondence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct MatchId(pub u32);

/// Identifies a canonical source comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ComparisonId(pub u32);

/// Which immutable snapshot a reference belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    /// Original tree.
    Old,
    /// Compared tree.
    New,
}

impl Side {
    /// Stable report label.
    pub fn as_str(self) -> &'static str {
        match self {
            Side::Old => "old",
            Side::New => "new",
        }
    }
}

/// A half-open byte range within a source buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct ByteRange {
    /// First included byte.
    pub start: u64,
    /// First excluded byte.
    pub end: u64,
}

impl ByteRange {
    /// Create an ordered pair of byte offsets.
    pub fn new(start: u64, end: u64) -> Self {
        debug_assert!(start <= end, "inverted byte range {start}..{end}");
        Self { start, end }
    }

    /// Represent an insertion point.
    pub fn empty_at(position: u64) -> Self {
        Self {
            start: position,
            end: position,
        }
    }

    /// Count the bytes in this range.
    pub fn len(self) -> u64 {
        self.end - self.start
    }

    /// Whether both endpoints coincide.
    pub fn is_empty(self) -> bool {
        self.start == self.end
    }

    /// Test membership of a byte offset.
    pub fn contains(self, position: u64) -> bool {
        self.start <= position && position < self.end
    }

    /// Test full containment including shared endpoints.
    pub fn contains_range(self, other: ByteRange) -> bool {
        self.start <= other.start && other.end <= self.end
    }

    /// Find the nonempty overlap, if any.
    pub fn intersect(self, other: ByteRange) -> Option<ByteRange> {
        let start = self.start.max(other.start);
        let end = self.end.min(other.end);
        (start < end).then_some(ByteRange { start, end })
    }

    /// Whether the ranges are disjoint or properly nested.
    pub fn is_laminar_with(self, other: ByteRange) -> bool {
        self.end <= other.start
            || other.end <= self.start
            || self.contains_range(other)
            || other.contains_range(self)
    }

    /// Convert to slice indices for an in-memory file.
    pub fn as_usize(self) -> Range<usize> {
        self.start as usize..self.end as usize
    }
}

impl From<Range<usize>> for ByteRange {
    fn from(range: Range<usize>) -> Self {
        ByteRange::new(range.start as u64, range.end as u64)
    }
}

impl From<Range<u64>> for ByteRange {
    fn from(range: Range<u64>) -> Self {
        ByteRange::new(range.start, range.end)
    }
}

impl From<ByteRange> for Range<usize> {
    fn from(range: ByteRange) -> Self {
        range.as_usize()
    }
}

/// Refers to original source bytes within one snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SourceSpan {
    /// Snapshot-local file index.
    pub file: FileId,
    /// Range within that file.
    pub range: ByteRange,
}

impl SourceSpan {
    /// Locate a range within a snapshot.
    pub fn new(file: FileId, range: ByteRange) -> Self {
        Self { file, range }
    }
}

/// Exact source reference with explicit snapshot identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SourceRef {
    /// Snapshot containing this span.
    pub side: Side,
    /// Location in the indicated snapshot.
    pub span: SourceSpan,
}

impl SourceRef {
    /// Bind a span to one side of the comparison.
    pub fn new(side: Side, span: SourceSpan) -> Self {
        Self { side, span }
    }
}
