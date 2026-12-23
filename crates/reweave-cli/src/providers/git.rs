//! Resolve selectors once, then read complete trees by object ID.

use std::{
    collections::BTreeSet,
    io::{self, BufRead, BufReader, Write},
    path::Path,
    process::{Command, Stdio},
};

use reweave_model::{EntryKind, RepoPath};

use super::{Blobs, Entry, Input, Tree, object_id, only_parent, output};

pub(super) fn command(root: &Path) -> Command {
    let mut git = Command::new("git");
    git.current_dir(root)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_COMMON_DIR")
        .env_remove("GIT_OBJECT_DIRECTORY")
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_OPTIONAL_LOCKS", "0");
    git
}

pub(super) fn capture(root: &Path, inputs: [Input<'_>; 2]) -> Result<([Tree; 2], Blobs), String> {
    let resolve = |input| {
        let Input::Revision(selector) = input else {
            return Ok(None);
        };
        let result = command(root)
            .args([
                "-c",
                "core.warnAmbiguousRefs=true",
                "rev-parse",
                "--verify",
                "--end-of-options",
                &format!("{selector}^{{commit}}"),
            ])
            .output()
            .map_err(|e| format!("revision {selector:?}: {e}"))?;
        // Git can resolve an ambiguous branch/tag name with a warning.
        if !result.status.success() || !result.stderr.is_empty() {
            return Err(format!(
                "git revision {selector:?}: {}",
                String::from_utf8_lossy(&result.stderr).trim()
            ));
        }
        object_id(String::from_utf8_lossy(&result.stdout).trim()).map(Some)
    };
    let to = resolve(inputs[1])?;
    let from = if matches!(inputs[0], Input::Parent) {
        parent(root, to.as_deref().ok_or("missing revision")?)?
    } else {
        resolve(inputs[0])?
    };
    let trees = [tree(root, from)?, tree(root, to)?];
    let blobs = blobs(command(root), [&trees[0], &trees[1]])?;
    Ok((trees, blobs))
}

fn parent(root: &Path, id: &str) -> Result<Option<String>, String> {
    // Read the actual header so a shallow boundary cannot masquerade as a root.
    let commit = output(command(root).args(["cat-file", "commit", id]))?;
    let parents = commit
        .split(|&b| b == b'\n')
        .take_while(|line| !line.is_empty())
        .filter_map(|line| line.strip_prefix(b"parent "))
        .map(|id| object_id(&String::from_utf8_lossy(id)))
        .collect::<Result<Vec<_>, _>>()?;
    only_parent(&parents)
}

fn tree(root: &Path, id: Option<String>) -> Result<Tree, String> {
    let Some(id) = id else {
        return Ok(Tree {
            label: "git:empty".into(),
            ..Tree::default()
        });
    };
    let bytes = output(command(root).args(["ls-tree", "-rz", "--full-tree", &id]))?;
    let mut entries = Vec::new();
    for record in bytes.split(|&b| b == 0).filter(|r| !r.is_empty()) {
        let tab = record
            .iter()
            .position(|&b| b == b'\t')
            .ok_or("bad Git tree entry")?;
        let path = RepoPath::from_bytes(&record[tab + 1..]).map_err(|e| e.to_string())?;
        let header = String::from_utf8_lossy(&record[..tab]);
        let fields = header.split_ascii_whitespace().collect::<Vec<_>>();
        let [mode, "blob", oid] = fields.as_slice() else {
            return Err(format!("unsupported Git entry {path}: {header}"));
        };
        let (kind, executable) = match *mode {
            "100644" => (EntryKind::Regular, false),
            "100755" => (EntryKind::Regular, true),
            "120000" => (EntryKind::Symlink, false),
            _ => return Err(format!("unsupported Git mode {mode} for {path}")),
        };
        entries.push(Entry {
            path,
            object: object_id(oid)?,
            kind,
            executable,
        });
    }
    Ok(Tree {
        label: format!("git:{id}"),
        entries,
    })
}

pub(super) fn blobs(mut git: Command, trees: [&Tree; 2]) -> Result<Blobs, String> {
    let ids = trees
        .into_iter()
        .flat_map(|tree| &tree.entries)
        .map(|e| e.object.as_str())
        .collect::<BTreeSet<_>>();
    if ids.is_empty() {
        return Ok(Blobs::new());
    }
    let mut child = git
        .args(["cat-file", "--batch"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("git cat-file: {e}"))?;
    let result = read_batch(
        child.stdin.take().unwrap(),
        BufReader::new(child.stdout.take().unwrap()),
        ids,
    );
    let status = child.wait().map_err(|e| format!("git cat-file: {e}"))?;
    let blobs = result.map_err(|e| format!("git cat-file: {e}"))?;
    if !status.success() {
        return Err(format!("git cat-file exited with {status}"));
    }
    Ok(blobs)
}

fn read_batch(
    mut requests: impl Write,
    mut response: impl BufRead,
    ids: BTreeSet<&str>,
) -> io::Result<Blobs> {
    let mut blobs = Blobs::new();
    // Interleave requests and responses so neither pipe fills while writing.
    for id in ids {
        writeln!(requests, "{id}")?;
        requests.flush()?;
        let mut line = String::new();
        response.read_line(&mut line)?;
        let fields = line.split_ascii_whitespace().collect::<Vec<_>>();
        let [actual, "blob", size] = fields.as_slice() else {
            return Err(io::Error::other(format!(
                "expected blob {id}, got {line:?}"
            )));
        };
        if *actual != id {
            return Err(io::Error::other("unexpected batch object ID"));
        }
        let mut bytes = vec![0; size.parse().map_err(io::Error::other)?];
        response.read_exact(&mut bytes)?;
        let mut end = [0];
        response.read_exact(&mut end)?;
        if end != *b"\n" {
            return Err(io::Error::other("invalid blob terminator"));
        }
        blobs.insert(id.to_owned(), bytes.into());
    }
    Ok(blobs)
}
