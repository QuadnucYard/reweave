//! Deterministic inventories for both memory and captured inputs.

use std::collections::BTreeSet;

use blake3::{Hasher, hash};
use serde::Serialize;

use crate::{PathError, RepoPath, SourceFile};

/// Capture rules and their observable effects.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Scope {
    /// Exclusions applied during enumeration, in canonical order.
    pub rules: BTreeSet<String>,
    /// Omitted paths, recording the outermost excluded directory.
    pub excluded: BTreeSet<RepoPath>,
}

/// A complete, sorted inventory with immutable shared payloads.
#[derive(Clone, Debug)]
pub struct Snapshot {
    label: String,
    scope: Scope,
    files: Vec<SourceFile>,
    digest: String,
}

impl Snapshot {
    /// Validate a full inventory and bind its identity to the capture policy.
    pub fn new(
        label: impl Into<String>,
        scope: Scope,
        mut files: Vec<SourceFile>,
    ) -> Result<Self, PathError> {
        files.sort_by(|a, b| a.path.cmp(&b.path));
        let mut paths = BTreeSet::new();
        let mut tree = Hasher::new_derive_key("reweave snapshot v1");
        tree.update(&(scope.rules.len() as u64).to_le_bytes());
        for rule in &scope.rules {
            field(&mut tree, rule);
        }
        for file in &files {
            let path = file.path.as_str();
            if !paths.insert(path)
                || path
                    .match_indices('/')
                    .any(|(i, _)| paths.contains(&path[..i]))
            {
                return Err(PathError(format!("colliding inventory path `{path}`")));
            }
            field(&mut tree, path);
            field(&mut tree, file.kind.as_str());
            tree.update(&[u8::from(file.executable)]);
            tree.update(&file.len().to_le_bytes());
            tree.update(hash(&file.bytes).as_bytes());
        }
        Ok(Self {
            label: label.into(),
            scope,
            files,
            digest: tree.finalize().to_hex().to_string(),
        })
    }

    /// Construct an in-memory tree of non-executable text files.
    pub fn from_texts<'a>(
        files: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> Result<Self, PathError> {
        let files = files
            .into_iter()
            .map(|(path, text)| Ok(SourceFile::new(RepoPath::new(path)?, text.as_bytes())))
            .collect::<Result<_, PathError>>()?;
        Self::new("memory", Scope::default(), files)
    }

    /// Provider and resolved input name, excluded from tree identity.
    pub fn label(&self) -> &str {
        &self.label
    }

    /// Policy used for this capture.
    pub fn scope(&self) -> &Scope {
        &self.scope
    }

    /// Entries in repository path order.
    pub fn files(&self) -> &[SourceFile] {
        &self.files
    }

    /// BLAKE3 digest of the scope rules and framed inventory.
    pub fn digest(&self) -> &str {
        &self.digest
    }
}

fn field(tree: &mut Hasher, value: &str) {
    tree.update(&(value.len() as u64).to_le_bytes());
    tree.update(value.as_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::EntryKind;

    #[test]
    fn identity_binds_content_modes_kinds_and_rules() {
        let a = SourceFile::new(RepoPath::new("a").unwrap(), b"".as_slice());
        let b = SourceFile::new(RepoPath::new("b").unwrap(), vec![0, 255]);
        assert_eq!(b.kind, EntryKind::Regular);
        assert!(b.text().is_none());
        let capture = |files| Snapshot::new("test", Scope::default(), files).unwrap();
        let tree = capture(vec![b.clone(), a.clone()]);
        assert_eq!(tree.files()[0], a);
        let mut variants = BTreeSet::new();
        let mut executable = a.clone();
        executable.executable = true;
        let mut link = b.clone();
        link.kind = EntryKind::Symlink;
        for files in [
            vec![a.clone(), b.clone()],
            vec![b.clone()],
            vec![a.clone(), link],
            vec![executable, b],
        ] {
            assert!(variants.insert(capture(files).digest));
        }
        let mut scope = Scope::default();
        scope.excluded.insert(RepoPath::new(".git").unwrap());
        let rebind = |scope| Snapshot::new("elsewhere", scope, tree.files.clone()).unwrap();
        assert_eq!(rebind(scope.clone()).digest, tree.digest);
        scope.rules.insert("target".into());
        assert_ne!(rebind(scope).digest, tree.digest);
    }

    #[test]
    fn reject_aliases_and_prefix_collisions() {
        for alias in ["a", "a/b", "C:/x", "a\\b"] {
            assert!(Snapshot::from_texts([("a", ""), (alias, "")]).is_err());
        }
        assert_ne!(
            RepoPath::from_bytes(b"a\xff").unwrap(),
            RepoPath::new("a%FF").unwrap()
        );
    }
}
