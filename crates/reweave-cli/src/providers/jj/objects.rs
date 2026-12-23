//! Read unique JJ objects through the backing store or bounded file reads.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    thread,
};

use reweave_model::EntryKind;

use super::{Blobs, Revision, Session, Tree, git};

impl Session<'_> {
    pub(super) fn blobs(
        &self,
        trees: &[Tree; 2],
        revisions: [Option<Revision>; 2],
    ) -> Result<Blobs, String> {
        if let Some(store) = git_store(self.root) {
            let mut git = git::command(self.root);
            git.arg("--git-dir").arg(store);
            return git::blobs(git, [&trees[0], &trees[1]]);
        }
        let mut unique = BTreeMap::new();
        for (tree, rev) in trees.iter().zip(&revisions) {
            let Some(rev) = rev else { continue };
            for entry in &tree.entries {
                if entry.kind == EntryKind::Symlink {
                    return Err(format!(
                        "cannot read JJ symlink {} without a Git store",
                        entry.path
                    ));
                }
                unique
                    .entry(&entry.object)
                    .or_insert((&rev.commit, entry.path.as_str()));
            }
        }
        let jobs = unique.into_iter().collect::<Vec<_>>();
        let mut blobs = Blobs::new();
        thread::scope(|scope| {
            let mut handles = Vec::new();
            for chunk in jobs.chunks(jobs.len().div_ceil(4).max(1)) {
                handles.push(scope.spawn(move || {
                    let mut batch = Blobs::new();
                    for &(object, (commit, path)) in chunk {
                        let exact = format!("root-file:{}", path.replace("%25", "%"));
                        let result = self
                            .command()
                            .args(["file", "show", "-r", commit, "--", &exact])
                            .output()
                            .map_err(|e| e.to_string())?;
                        if !result.status.success() || !result.stderr.is_empty() {
                            return Err(format!(
                                "jj file show {path}: {}",
                                String::from_utf8_lossy(&result.stderr).trim()
                            ));
                        }
                        batch.insert(object.clone(), result.stdout.into());
                    }
                    Ok::<_, String>(batch)
                }));
            }
            for handle in handles {
                blobs.extend(handle.join().map_err(|_| "JJ reader failed")??);
            }
            Ok(blobs)
        })
    }
}

fn git_store(root: &Path) -> Option<PathBuf> {
    let mut repo = root.join(".jj/repo");
    if repo.is_file() {
        let path = fs::read_to_string(&repo).ok()?;
        repo = repo.parent()?.join(path.trim());
    }
    let store = repo.join("store");
    if fs::read_to_string(store.join("type")).ok()?.trim() != "git" {
        return None;
    }
    let target = fs::read_to_string(store.join("git_target")).ok()?;
    if target.trim().is_empty() {
        return None;
    }
    let mut git = store.join(target.trim());
    if git.is_file() {
        let file = fs::read_to_string(&git).ok()?;
        git = git
            .parent()?
            .join(file.trim().strip_prefix("gitdir:")?.trim());
    }
    git.is_dir().then(|| git.canonicalize().ok()).flatten()
}

#[cfg(test)]
mod tests {
    use tempfile::tempdir;

    use super::*;

    #[test]
    fn resolves_store_and_gitfile_targets_relative_to_their_owner() {
        let dir = tempdir().unwrap();
        let store = dir.path().join(".jj/repo/store");
        fs::create_dir_all(&store).unwrap();
        fs::write(store.join("type"), "git").unwrap();
        fs::write(store.join("git_target"), "../../../.git").unwrap();
        fs::write(dir.path().join(".git"), "gitdir: actual").unwrap();
        let actual = dir.path().join("actual");
        fs::create_dir(&actual).unwrap();
        assert_eq!(git_store(dir.path()), Some(actual.canonicalize().unwrap()));
    }
}
