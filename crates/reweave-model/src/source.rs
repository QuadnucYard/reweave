//! Immutable source files and content classification.

use std::sync::Arc;

use crate::path::RepoPath;

/// How a snapshot entry should be interpreted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    /// Text or binary regular file whose bytes are available.
    Regular,
    /// Symbolic link; `bytes` hold the link target, never the followed content.
    Symlink,
}

impl EntryKind {
    /// Stable spelling for reports.
    pub fn as_str(self) -> &'static str {
        match self {
            EntryKind::Regular => "regular",
            EntryKind::Symlink => "symlink",
        }
    }
}

/// One immutable entry of a comparison snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceFile {
    /// Location within the inventory.
    pub path: RepoPath,
    /// A regular file or a literal link.
    pub kind: EntryKind,
    /// Whether the regular file has execute permission.
    pub executable: bool,
    /// Exact content or link destination.
    pub bytes: Arc<[u8]>,
}

impl SourceFile {
    /// Construct a non-executable regular file, including opaque data.
    pub fn new(path: RepoPath, bytes: impl Into<Arc<[u8]>>) -> Self {
        Self {
            path,
            kind: EntryKind::Regular,
            executable: false,
            bytes: bytes.into(),
        }
    }

    /// Whether line-based review can safely interpret these bytes as text.
    pub fn is_text(&self) -> bool {
        self.text().is_some()
    }

    /// UTF-8 content of a regular file without NUL bytes.
    pub fn text(&self) -> Option<&str> {
        if self.kind == EntryKind::Regular && !self.bytes.contains(&0) {
            std::str::from_utf8(&self.bytes).ok()
        } else {
            None
        }
    }

    /// Number of original bytes.
    pub fn len(&self) -> u64 {
        self.bytes.len() as u64
    }

    /// Whether the payload has zero bytes.
    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }
}
