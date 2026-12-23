//! Repository-relative, normalized paths used by snapshot providers.

use std::fmt;

use serde::Serialize;

/// A normalized repository-relative path.
///
/// Paths always use `/` as the separator, are relative, and contain no `.`
/// or `..` components.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(transparent)]
pub struct RepoPath(Box<str>);

#[derive(Debug, Clone, PartialEq, Eq)]
/// An invalid or colliding repository path.
pub struct PathError(pub(crate) String);

impl fmt::Display for PathError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for PathError {}

impl RepoPath {
    /// Validates and stores a repository-relative path.
    pub fn new(path: impl AsRef<str>) -> Result<Self, PathError> {
        Self::from_bytes(path.as_ref().as_bytes())
    }

    /// Encode invalid UTF-8 and literal percent signs without merging distinct names.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, PathError> {
        let mut path = String::new();
        for chunk in bytes.utf8_chunks() {
            path.push_str(&chunk.valid().replace('%', "%25"));
            for byte in chunk.invalid() {
                use std::fmt::Write;
                write!(path, "%{byte:02X}").unwrap();
            }
        }
        if path.is_empty() {
            return Err(PathError("empty path".into()));
        }
        if path.contains('\0') {
            return Err(PathError("path contains NUL".into()));
        }
        if path.starts_with('/')
            || path.contains('\\')
            || (path.as_bytes().get(1) == Some(&b':') && path.as_bytes()[0].is_ascii_alphabetic())
        {
            return Err(PathError(format!(
                "absolute path `{path}` is not repository-relative"
            )));
        }
        for component in path.split('/') {
            if component.is_empty() {
                return Err(PathError(format!(
                    "path `{path}` contains an empty component"
                )));
            }
            if component == "." || component == ".." {
                return Err(PathError(format!("path `{path}` is not normalized")));
            }
        }
        Ok(Self(path.into()))
    }

    /// Return the lossless slash-separated wire spelling.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Return the final component.
    pub fn file_name(&self) -> &str {
        self.0.rsplit('/').next().unwrap_or(&self.0)
    }

    /// Return the suffix following the last dot in the basename.
    pub fn extension(&self) -> Option<&str> {
        let name = self.file_name();
        name.rsplit_once('.').map(|(_, ext)| ext)
    }

    /// Append a validated relative path.
    pub fn join(&self, child: &str) -> Result<Self, PathError> {
        let child = Self::new(child)?;
        Ok(Self(format!("{}/{}", self.0, child.0).into()))
    }

    /// Test a literal wire prefix.
    pub fn starts_with(&self, prefix: &str) -> bool {
        self.0.starts_with(prefix)
    }
}

impl fmt::Display for RepoPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_non_normalized_paths() {
        assert!(RepoPath::new("").is_err());
        assert!(RepoPath::new("/abs").is_err());
        assert!(RepoPath::new("a//b").is_err());
        assert!(RepoPath::new("a/../b").is_err());
        assert!(RepoPath::new("a/./b").is_err());
        assert_eq!(
            RepoPath::new("src/parser.rs").unwrap().as_str(),
            "src/parser.rs"
        );
    }

    #[test]
    fn exposes_extension_and_name() {
        let path = RepoPath::new("languages/rust/entities.scm").unwrap();
        assert_eq!(path.file_name(), "entities.scm");
        assert_eq!(path.extension(), Some("scm"));
        assert_eq!(
            path.join("src").unwrap().as_str(),
            "languages/rust/entities.scm/src"
        );
    }
}
