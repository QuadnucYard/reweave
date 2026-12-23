//! Canonical correspondence and change model.
//!
//! These structures are the authoritative result. Presentation projections
//! (terminal, JSON, filters) must be derived from them.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::{
    Alternative, Diagnostic, Distribution, EntityMatch, SourceSpan,
    forest::SourceForest,
    ids::{ByteRange, ComparisonId, EntityId, FileId, MatchId, Side, SourceRef},
};

/// Independent structural and content change properties.
#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct ChangeProperties {
    /// Independent physical or member movement.
    pub relocated: bool,
    /// Relocation explained by a corresponding ancestor or file-root move.
    pub inherited_relocation: bool,
    /// The declared name changed.
    pub renamed: bool,
    /// The declaration left its lexical parent.
    pub reparented: bool,
    /// Relative position changed among continuing siblings.
    pub reordered: bool,
    /// Directly owned bytes changed.
    pub modified: bool,
    /// New declaration with no accepted predecessor.
    pub added: bool,
    /// Old declaration with no accepted continuation.
    pub deleted: bool,
}

/// One entity-level change record.
#[derive(Debug, Clone, Serialize)]
pub struct EntityChange {
    /// Primary edge for continuing entities.
    pub match_id: Option<MatchId>,
    /// A retained original with identical core bytes, for additions only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub possible_copy_of: Option<EntityId>,
    /// Original declaration if present.
    pub old: Option<EntityId>,
    /// Compared declaration if present.
    pub new: Option<EntityId>,
    /// Original location.
    pub old_path: Option<String>,
    /// Compared location.
    pub new_path: Option<String>,
    /// Original declared name.
    pub old_name: Option<String>,
    /// Compared declared name.
    pub new_name: Option<String>,
    /// Original position among siblings.
    pub old_ordinal: Option<u32>,
    /// Compared position among siblings.
    pub new_ordinal: Option<u32>,
    /// Independent movement and edit facts.
    pub properties: ChangeProperties,
}

impl EntityChange {
    /// Whether this change introduces a declaration.
    pub fn is_addition(&self) -> bool {
        self.properties.added
    }

    /// Whether this change removes a declaration.
    pub fn is_deletion(&self) -> bool {
        self.properties.deleted
    }

    /// A matched item whose content is unchanged and whose only change is
    /// physical relocation (including relocation inherited from an ancestor).
    pub fn is_pure_move(&self) -> bool {
        self.match_id.is_some()
            && !self.properties.modified
            && !self.properties.added
            && !self.properties.deleted
            && !self.properties.renamed
            && !self.properties.reordered
            && (self.properties.relocated
                || self.properties.inherited_relocation
                || self.properties.reparented)
    }
}

/// Exact edit over original source references.
///
/// `Equal` ranges must be byte-identical. Replacements are represented as a
/// deletion immediately followed by an insertion.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SourceEdit {
    /// Identical bytes on both sides.
    Equal {
        /// Range in the original source.
        old: SourceRef,
        /// Range in the compared source.
        new: SourceRef,
    },
    /// Removed original bytes.
    Delete {
        /// Range in the original source.
        old: SourceRef,
    },
    /// Newly present bytes.
    Insert {
        /// Range in the compared source.
        new: SourceRef,
    },
    /// The two ranges differ only by leading indentation. This keeps
    /// indentation changes out of line-churn presentation while preserving
    /// both exact source ranges.
    Indentation {
        /// Range in the original source.
        old: SourceRef,
        /// Range in the compared source.
        new: SourceRef,
    },
}

/// Whether two source slices are equal after stripping leading spaces/tabs
/// from every line, with at least one line's indentation actually differing.
pub fn indentation_only(old: &[u8], new: &[u8]) -> bool {
    fn lines(bytes: &[u8]) -> impl Iterator<Item = &[u8]> {
        bytes.split_inclusive(|byte| *byte == b'\n')
    }
    fn content(line: &[u8]) -> &[u8] {
        let offset = line
            .iter()
            .position(|byte| !matches!(byte, b' ' | b'\t'))
            .unwrap_or(line.len());
        &line[offset..]
    }

    let mut changed = false;
    let mut old_lines = lines(old);
    let mut new_lines = lines(new);
    loop {
        match (old_lines.next(), new_lines.next()) {
            (Some(old_line), Some(new_line)) => {
                if old_line != new_line {
                    changed = true;
                }
                if content(old_line) != content(new_line) {
                    return false;
                }
            }
            (None, None) => return changed,
            _ => return false,
        }
    }
}

/// Identifies who owns a canonical comparison unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ComparisonOwner {
    /// Fragments directly owned by a continuing pair.
    Match(MatchId),
    /// Fragments of a removed declaration.
    DeletedEntity(EntityId),
    /// Fragments of a new declaration.
    AddedEntity(EntityId),
    /// A matched pair of file roots (bookkeeping correspondence).
    Root(FileId),
    /// Residual source owned directly by a file whose roots are not matched.
    OldFileRoot(FileId),
    /// Residual source in an unpaired new file.
    NewFileRoot(FileId),
}

/// A non-overlapping accounting unit on each source side.
#[derive(Debug, Clone, Serialize)]
pub struct SourceComparison {
    /// Index in the comparison stream.
    pub id: ComparisonId,
    /// Structural scope of these edits.
    pub owner: ComparisonOwner,
    /// Original regions consumed in order.
    pub old_parts: Vec<SourceSpan>,
    /// Compared regions consumed in order.
    pub new_parts: Vec<SourceSpan>,
    /// Exact script over the two sequences.
    pub edits: Vec<SourceEdit>,
}

/// Result of the canonical coverage verifier.
#[derive(Debug, Clone, Default, Serialize)]
pub struct CoverageReport {
    /// Whether all required integrity checks passed.
    pub complete: bool,
    /// Unchecked state or invariant violations.
    pub errors: Vec<String>,
}

/// Repository-level diff, independent of display grouping.
#[derive(Debug, Clone)]
pub struct RepositoryDiff {
    /// Original inventory and layout.
    pub old: SourceForest,
    /// Compared inventory and layout.
    pub new: SourceForest,
    /// Entity-level primary correspondences only. File roots are bookkeeping
    /// matches kept in `root_matches`.
    pub matches: Vec<EntityMatch>,
    /// Candidate edges outside the assignment.
    pub alternatives: Vec<Alternative>,
    /// Declaration-level facts, including unchanged continuations.
    pub changes: Vec<EntityChange>,
    /// Parents contributing children to multiple destinations.
    pub splits: Vec<Distribution>,
    /// Parents receiving children from multiple origins.
    pub consolidations: Vec<Distribution>,
    /// Exact accounting of both inventories.
    pub comparisons: Vec<SourceComparison>,
    /// Old file root to new file root, used for residual alignment.
    pub root_matches: BTreeMap<FileId, FileId>,
    /// Analysis limitations and notes.
    pub diagnostics: Vec<Diagnostic>,
    /// Outcome of byte and ownership checks.
    pub coverage: CoverageReport,
}

impl RepositoryDiff {
    /// Compare complete inventories including empty entries, modes and links.
    pub fn has_changes(&self) -> bool {
        self.old.files() != self.new.files()
    }

    /// Resolve a primary edge by its dense ID.
    pub fn match_by_id(&self, id: MatchId) -> Option<&EntityMatch> {
        self.matches
            .get(id.0 as usize)
            .filter(|entry| entry.id == id)
    }

    /// Byte size of a canonical range for statistics.
    pub fn side_span(&self, reference: SourceRef) -> ByteRange {
        reference.span.range
    }

    /// Find the continuation of an old declaration.
    pub fn old_match_for(&self, entity: EntityId) -> Option<&EntityMatch> {
        self.matches.iter().find(|entry| entry.old == entity)
    }

    /// Find the predecessor of a new declaration.
    pub fn new_match_for(&self, entity: EntityId) -> Option<&EntityMatch> {
        self.matches.iter().find(|entry| entry.new == entity)
    }

    /// Stable label for a side of this comparison.
    pub fn side_name(&self, side: Side) -> &'static str {
        side.as_str()
    }
}
