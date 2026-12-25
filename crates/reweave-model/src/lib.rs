//! Source trees and lossless declaration layouts.

pub mod correspondence;
pub mod diff;
pub mod entity;
pub mod forest;
pub mod ids;
pub mod path;
pub mod snapshot;
pub mod source;
pub mod verify;

pub use correspondence::{
    Alternative, Contribution, Distribution, EntityMatch, MatchEvidence, MatchState,
};
pub use diff::{
    ChangeProperties, ComparisonOwner, CoverageReport, EntityChange, RepositoryDiff,
    SourceComparison, SourceEdit, indentation_only,
};
pub use entity::{Entity, EntityCategory, EntityExtent, MatchRole, SourcePart, Token, TokenClass};
pub use forest::{CommentSyntax, Diagnostic, FileSyntax, Severity, SourceForest};
pub use ids::{ByteRange, ComparisonId, EntityId, FileId, MatchId, Side, SourceRef, SourceSpan};
pub use path::{PathError, RepoPath};
pub use snapshot::{Scope, Snapshot};
pub use source::{EntryKind, SourceFile};
