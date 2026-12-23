//! Source trees and lossless declaration layouts.

pub mod entity;
pub mod forest;
pub mod ids;
pub mod path;
pub mod snapshot;
pub mod source;
pub mod verify;
pub use entity::{Entity, EntityCategory, EntityExtent, MatchRole, SourcePart, Token, TokenClass};
pub use forest::{Diagnostic, Severity, SourceForest};
pub use ids::{ByteRange, ComparisonId, EntityId, FileId, MatchId, Side, SourceRef, SourceSpan};
pub use path::{PathError, RepoPath};
pub use snapshot::{Scope, Snapshot};
pub use source::{EntryKind, SourceFile};
