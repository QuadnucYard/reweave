//! Read both stored JJ revisions at one operation without snapshotting.

mod objects;

use std::{path::Path, process::Command, str};

use reweave_model::{EntryKind, RepoPath};

use super::{Blobs, Entry, Input, Tree, git, only_parent, output};

const LOG: &str = r#"commit_id ++ " " ++ change_id ++ " " ++ conflict ++ " " ++ parents.map(|p| p.commit_id() ++ " " ++ p.change_id() ++ " " ++ p.conflict()).join(" ") ++ "\n""#;
const LIST: &str = r#"path ++ "\0" ++ self.file_type() ++ "\0" ++ self.executable() ++ "\0" ++ self.normal_value() ++ "\0""#;

struct Session<'a> {
    root: &'a Path,
    operation: String,
}

#[derive(Clone)]
struct Revision {
    commit: String,
    change: String,
    conflict: bool,
}

enum Selection {
    Absent,
    Resolved(Revision, Vec<Revision>),
    Unknown(String),
}

pub(super) fn capture(root: &Path, inputs: [Input<'_>; 2]) -> Result<([Tree; 2], Blobs), String> {
    let session = Session::pin(root)?;
    let from = session.resolve(inputs[0])?;
    let to = session.resolve(inputs[1])?;
    // Check both selections for ambiguity or conflicts before considering Git.
    if let Selection::Unknown(error) = &from {
        return fallback(root, inputs, error);
    }
    if let Selection::Unknown(error) = &to {
        return fallback(root, inputs, error);
    }
    let old = match (&from, &to) {
        (Selection::Resolved(rev, _), _) => Some(rev.clone()),
        (_, Selection::Resolved(_, parents)) if matches!(inputs[0], Input::Parent) => {
            only_parent(parents)?
        }
        _ => None,
    };
    let new = match to {
        Selection::Resolved(rev, _) => Some(rev),
        _ => None,
    };
    let trees = [session.list(old.as_ref())?, session.list(new.as_ref())?];
    let blobs = session.blobs(&trees, [old, new])?;
    Ok((trees, blobs))
}

fn fallback(
    root: &Path,
    inputs: [Input<'_>; 2],
    error: &str,
) -> Result<([Tree; 2], Blobs), String> {
    if !root.join(".git").exists() || inputs.iter().any(|i| matches!(i, Input::Live(_))) {
        return Err(error.into());
    }
    let (mut trees, blobs) =
        git::capture(root, inputs).map_err(|e| format!("{error}\nGit fallback failed: {e}"))?;
    for tree in &mut trees {
        tree.label.push_str(" (Git fallback from JJ)");
    }
    Ok((trees, blobs))
}

fn command(root: &Path) -> Command {
    let mut jj = Command::new("jj");
    jj.current_dir(root)
        .args(["--ignore-working-copy", "--no-pager", "--color", "never"]);
    jj
}

impl<'a> Session<'a> {
    fn pin(root: &'a Path) -> Result<Self, String> {
        let id = output(command(root).args([
            "op",
            "log",
            "--limit",
            "1",
            "--no-graph",
            "-T",
            "if(current_operation,id)",
        ]))?;
        let operation = String::from_utf8(id).map_err(|e| e.to_string())?;
        if operation.len() != 128 || !operation.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("cannot pin the current JJ operation".into());
        }
        Ok(Self { root, operation })
    }

    fn command(&self) -> Command {
        let mut jj = command(self.root);
        jj.args(["--at-operation", &self.operation]);
        jj
    }

    fn resolve(&self, input: Input<'_>) -> Result<Selection, String> {
        let Input::Revision(selector) = input else {
            return Ok(Selection::Absent);
        };
        let bytes = match output(self.command().args([
            "log",
            "--no-graph",
            "--limit",
            "2",
            "-r",
            selector,
            "-T",
            LOG,
        ])) {
            Ok(bytes) => bytes,
            Err(e)
                if e.starts_with("jj: Error: Failed to parse revset: Syntax error")
                    || (e.starts_with("jj: Error: Revision ")
                        && e.lines()
                            .next()
                            .is_some_and(|line| line.ends_with("doesn't exist"))) =>
            {
                return Ok(Selection::Unknown(e));
            }
            Err(e) => return Err(e),
        };
        let text = str::from_utf8(&bytes).map_err(|e| e.to_string())?;
        let mut lines = text.lines();
        let line = lines
            .next()
            .ok_or_else(|| format!("JJ selector {selector:?} is empty"))?;
        if lines.next().is_some() {
            return Err(format!("ambiguous JJ selector {selector:?}"));
        }
        let mut parts = line.split_ascii_whitespace();
        let mut revisions = Vec::new();
        while let Some(id) = parts.next() {
            let commit = valid_id(id)?;
            let change = parts.next().ok_or("missing JJ change ID")?.to_owned();
            let conflict = parts
                .next()
                .and_then(|s| s.parse().ok())
                .ok_or("missing JJ conflict state")?;
            revisions.push(Revision {
                commit,
                change,
                conflict,
            });
        }
        let mut revisions = revisions.into_iter();
        let rev = revisions.next().ok_or("missing JJ commit ID")?;
        rev.check()?;
        Ok(Selection::Resolved(rev, revisions.collect()))
    }

    fn list(&self, revision: Option<&Revision>) -> Result<Tree, String> {
        let Some(rev) = revision else {
            return Ok(Tree {
                label: "jj:empty".into(),
                ..Tree::default()
            });
        };
        rev.check()?;
        let list = output(
            self.command()
                .args(["file", "list", "-r", &rev.commit, "-T", LIST]),
        )?;
        let mut entries = Vec::new();
        if !list.is_empty() {
            let fields = list
                .strip_suffix(&[0])
                .ok_or("incomplete JJ file list")?
                .split(|&b| b == 0)
                .collect::<Vec<_>>();
            for record in fields.chunks(4) {
                let [name, kind, mode, oid] = record else {
                    return Err("incomplete JJ file entry".into());
                };
                let name = str::from_utf8(name).map_err(|e| e.to_string())?;
                #[cfg(windows)]
                let name = name.replace('\\', "/");
                let path = RepoPath::new(name).map_err(|e| e.to_string())?;
                let kind = match *kind {
                    b"file" => EntryKind::Regular,
                    b"symlink" => EntryKind::Symlink,
                    _ => return Err(format!("unsupported JJ entry at {path}")),
                };
                let executable = match *mode {
                    b"true" => true,
                    b"false" => false,
                    _ => return Err(format!("invalid JJ mode for {path}")),
                };
                let object = valid_id(&String::from_utf8_lossy(oid))?;
                entries.push(Entry {
                    path,
                    object,
                    kind,
                    executable,
                });
            }
        }
        Ok(Tree {
            label: format!(
                "jj:{} change {} operation {}",
                rev.commit, rev.change, self.operation
            ),
            entries,
        })
    }
}

impl Revision {
    fn check(&self) -> Result<(), String> {
        if self.conflict {
            return Err(format!(
                "JJ revision {} contains conflicts, unsupported in two-tree review",
                self.commit
            ));
        }
        Ok(())
    }
}

fn valid_id(id: &str) -> Result<String, String> {
    if id.len() == 128 && id.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(id.to_owned())
    } else {
        super::object_id(id)
    }
}
