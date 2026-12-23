//! Live inventory capture with explicit exclusions and change detection.

#[cfg(unix)]
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
#[cfg(windows)]
use std::os::windows::fs::OpenOptionsExt;
use std::{
    collections::BTreeMap,
    fs::{self, Metadata, OpenOptions},
    io::{self, Read},
    path::{Path, PathBuf},
    time::SystemTime,
};

use clap::{Args, ValueEnum};
use glob::Pattern;
use reweave_model::{EntryKind, RepoPath, Scope, Snapshot, SourceFile};

#[derive(Args, Default)]
pub(crate) struct Capture {
    /// Include live files or omit common build directories.
    #[arg(long, value_enum,default_value_t=Preset::All)]
    scope: Preset,
    /// Exclude a glob from directory capture. May be repeated.
    #[arg(long, value_name = "PATTERN")]
    exclude: Vec<Pattern>,
}

#[derive(Clone, Copy, Default, ValueEnum)]
enum Preset {
    #[default]
    All,
    Review,
}

impl Capture {
    pub(crate) fn read(&self, path: &Path) -> Result<Snapshot, String> {
        self.capture(path)
            .map_err(|e| format!("cannot capture {}: {e}", path.display()))
    }

    fn capture(&self, path: &Path) -> io::Result<Snapshot> {
        let directory = fs::symlink_metadata(path)?.is_dir();
        let mut scope = Scope::default();
        if directory {
            scope
                .rules
                .extend([".git", ".jj", ".hg", ".svn"].map(String::from));
            if matches!(self.scope, Preset::Review) {
                scope
                    .rules
                    .extend(["target", "node_modules", ".venv", "__pycache__"].map(String::from));
            }
            scope
                .rules
                .extend(self.exclude.iter().map(ToString::to_string));
        }
        let patterns = scope
            .rules
            .iter()
            .map(|s| Pattern::new(s).map_err(io::Error::other))
            .collect::<io::Result<Vec<_>>>()?;
        let first = inventory(path, directory, &patterns, &mut scope)?;
        let mut files = Vec::new();
        for (name, (path, stamp)) in &first {
            files.push(
                read_entry(name, path, stamp)
                    .map_err(|e| io::Error::new(e.kind(), format!("read {name}: {e}")))?,
            );
        }
        if first != inventory(path, directory, &patterns, &mut scope)? {
            return Err(io::Error::other("input-changed during capture"));
        }
        let kind = if directory { "directory" } else { "file" };
        Snapshot::new(format!("{kind}:{}", path.display()), scope, files).map_err(io::Error::other)
    }
}

type Inventory = BTreeMap<RepoPath, (PathBuf, Stamp)>;

fn inventory(
    root: &Path,
    directory: bool,
    patterns: &[Pattern],
    scope: &mut Scope,
) -> io::Result<Inventory> {
    let mut files = Inventory::new();
    let mut pending = vec![root.to_owned()];
    while let Some(path) = pending.pop() {
        let meta = fs::symlink_metadata(&path)?;
        if directory && path == root {
            if !meta.is_dir() {
                return Err(io::Error::other("input-changed at root"));
            }
        } else {
            let components = if directory {
                path.strip_prefix(root).map_err(io::Error::other)?
            } else {
                Path::new(
                    path.file_name()
                        .ok_or_else(|| io::Error::other("missing basename"))?,
                )
            };
            let raw = components
                .iter()
                .map(|s| s.as_encoded_bytes())
                .collect::<Vec<_>>()
                .join(&b'/');
            let name = RepoPath::from_bytes(&raw).map_err(io::Error::other)?;
            if patterns
                .iter()
                .any(|p| p.matches(name.as_str()) || p.matches(name.file_name()))
            {
                scope.excluded.insert(name);
                continue;
            }
            if !meta.is_dir() {
                if !meta.is_file() && !meta.is_symlink() {
                    return Err(io::Error::other(format!("unsupported entry {name}")));
                }
                files.insert(name, (path, Stamp::new(&meta)?));
                continue;
            }
        }
        for entry in fs::read_dir(path)? {
            pending.push(entry?.path());
        }
    }
    Ok(files)
}

#[derive(PartialEq, Eq)]
struct Stamp {
    link: bool,
    len: u64,
    modified: SystemTime,
    executable: bool,
    #[cfg(unix)]
    identity: (u64, u64, i64, i64),
}

impl Stamp {
    fn new(meta: &Metadata) -> io::Result<Self> {
        Ok(Self {
            link: meta.is_symlink(),
            len: meta.len(),
            modified: meta.modified()?,
            #[cfg(unix)]
            executable: meta.is_file() && meta.mode() & 0o111 != 0,
            #[cfg(not(unix))]
            executable: false,
            #[cfg(unix)]
            identity: (meta.dev(), meta.ino(), meta.ctime(), meta.ctime_nsec()),
        })
    }
}

fn read_entry(name: &RepoPath, path: &Path, stamp: &Stamp) -> io::Result<SourceFile> {
    let changed = || io::Error::other("input-changed during capture");
    let (kind, bytes) = if stamp.link {
        (
            EntryKind::Symlink,
            fs::read_link(path)?.into_os_string().into_encoded_bytes(),
        )
    } else {
        let mut open = OpenOptions::new();
        open.read(true);
        #[cfg(unix)]
        open.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
        #[cfg(windows)]
        open.custom_flags(0x0020_0000); // FILE_FLAG_OPEN_REPARSE_POINT
        let mut file = open.open(path)?;
        if Stamp::new(&file.metadata()?)? != *stamp {
            return Err(changed());
        }
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        if bytes.len() as u64 != stamp.len || Stamp::new(&file.metadata()?)? != *stamp {
            return Err(changed());
        }
        (EntryKind::Regular, bytes)
    };
    Ok(SourceFile {
        path: name.clone(),
        kind,
        bytes: bytes.into(),
        executable: stamp.executable,
    })
}

#[cfg(test)]
mod tests {
    use tempfile::tempdir;

    use super::*;

    #[test]
    fn changed_entry_is_not_accepted_as_captured() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("entry");
        fs::write(&path, []).unwrap();
        let stamp = Stamp::new(&fs::metadata(&path).unwrap()).unwrap();
        fs::write(&path, b"longer").unwrap();
        let error = read_entry(&RepoPath::new("entry").unwrap(), &path, &stamp).unwrap_err();
        assert!(error.to_string().contains("input-changed"));
    }
}
