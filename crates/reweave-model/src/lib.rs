//! Immutable source trees and repository-relative names.

pub mod path;
pub mod snapshot;
pub mod source;

pub use path::{PathError, RepoPath};
pub use snapshot::{Scope, Snapshot};
pub use source::{EntryKind, SourceFile};
