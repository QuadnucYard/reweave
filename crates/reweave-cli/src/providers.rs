//! Capture complete immutable inputs before starting review.

pub(crate) mod directory;
mod git;
mod jj;

use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
};

use reweave_model::{EntryKind, RepoPath, Scope, Snapshot, SourceFile};

use crate::args::DiffArgs;

#[derive(Clone, Copy)]
enum Input<'a> {
    Live(&'a Path),
    Revision(&'a str),
    Parent,
}

fn classify(path: &Path) -> Result<Input<'_>, String> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(Input::Live(path)),
        Err(e)
            if e.kind() == io::ErrorKind::NotFound
                && !path.is_absolute()
                && !path.starts_with(".")
                && !path.starts_with("..") =>
        {
            path.to_str()
                .filter(|s| !s.is_empty())
                .map(Input::Revision)
                .ok_or_else(|| format!("invalid revision {}", path.display()))
        }
        Err(e) => Err(format!("cannot capture {}: {e}", path.display())),
    }
}

pub(crate) fn capture(args: &DiffArgs) -> Result<[Snapshot; 2], String> {
    let inputs = match (&args.from, &args.to, &args.rev) {
        (Some(from), Some(to), None) => [classify(from)?, classify(to)?],
        (None, None, Some(rev)) => [Input::Parent, Input::Revision(rev)],
        _ => return Err("specify -r or both -f and -t".into()),
    };
    if let [Input::Live(from), Input::Live(to)] = inputs {
        return Ok([args.capture.read(from)?, args.capture.read(to)?]);
    }

    let root = discover(args.repository.as_deref().unwrap_or(Path::new(".")))?;
    let ([old, new], blobs) = if root.join(".jj").is_dir() {
        jj::capture(&root, inputs)?
    } else {
        git::capture(&root, inputs)?
    };
    let build = |input, tree: Tree| match input {
        Input::Live(path) => args.capture.read(path),
        _ => tree.snapshot(&blobs),
    };
    Ok([build(inputs[0], old)?, build(inputs[1], new)?])
}

fn discover(start: &Path) -> Result<PathBuf, String> {
    let start = start
        .canonicalize()
        .map_err(|e| format!("repository {}: {e}", start.display()))?;
    for dir in start.ancestors() {
        if dir.join(".jj").is_dir()
            || dir.join(".git").exists()
            || (dir.join("HEAD").is_file() && dir.join("objects").is_dir())
        {
            return Ok(dir.into());
        }
    }
    Err(format!("no repository found from {}", start.display()))
}

#[derive(Default)]
struct Tree {
    label: String,
    entries: Vec<Entry>,
}

struct Entry {
    path: RepoPath,
    object: String,
    kind: EntryKind,
    executable: bool,
}

type Blobs = BTreeMap<String, Arc<[u8]>>;

impl Tree {
    fn snapshot(self, blobs: &Blobs) -> Result<Snapshot, String> {
        let files = self
            .entries
            .into_iter()
            .map(|entry| {
                let bytes = blobs
                    .get(&entry.object)
                    .ok_or_else(|| format!("missing blob for {}", entry.path))?;
                Ok(SourceFile {
                    path: entry.path,
                    kind: entry.kind,
                    executable: entry.executable,
                    bytes: bytes.clone(),
                })
            })
            .collect::<Result<_, String>>()?;
        Snapshot::new(self.label, Scope::default(), files).map_err(|e| e.to_string())
    }
}

fn output(command: &mut Command) -> Result<Vec<u8>, String> {
    let name = command.get_program().to_string_lossy().into_owned();
    let result = command.output().map_err(|e| format!("{name}: {e}"))?;
    if !result.status.success() {
        return Err(format!(
            "{name}: {}",
            String::from_utf8_lossy(&result.stderr).trim()
        ));
    }
    Ok(result.stdout)
}

fn object_id(id: &str) -> Result<String, String> {
    if matches!(id.len(), 40 | 64) && id.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(id.to_owned())
    } else {
        Err(format!("invalid object ID {id:?}"))
    }
}

fn only_parent<T: Clone>(parents: &[T]) -> Result<Option<T>, String> {
    match parents {
        [] => Ok(None),
        [id] => Ok(Some(id.clone())),
        _ => Err("merge revision requires explicit -f and -t endpoints".into()),
    }
}
