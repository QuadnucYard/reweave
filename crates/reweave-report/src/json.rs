//! Stream a canonical comparison without cloning the forest or its payloads.

use std::io::Write;

use reweave_model::{Entity, EntityId, FileId, RepositoryDiff, Snapshot, SourceForest};
use serde::{
    Serialize,
    ser::{SerializeSeq, SerializeStruct, Serializer},
};
use serde_json::Error;

/// Capture provenance, policy and JSON encoding choices.
pub struct JsonOptions<'a> {
    /// Original input, including its scope and digest.
    pub old: &'a Snapshot,
    /// Compared input, including its scope and digest.
    pub new: &'a Snapshot,
    /// Validated grammar and profile identifier.
    pub profile: &'a str,
    /// Bundled language names available during extraction.
    pub languages: &'a [&'a str],
    /// Bundled grammar releases available during extraction.
    pub grammars: &'a [&'a str],
    /// Whether tentative pairs were excluded.
    pub strict: bool,
    /// Embed every source payload.
    pub self_contained: bool,
    /// Indent the document.
    pub pretty: bool,
}

/// Write a single unfiltered UTF-8 JSON value followed by LF.
pub fn write_json(
    diff: &RepositoryDiff,
    options: &JsonOptions<'_>,
    mut out: impl Write,
) -> Result<(), Error> {
    let projection = Projection { diff, options };
    if options.pretty {
        serde_json::to_writer_pretty(&mut out, &projection)?;
    } else {
        serde_json::to_writer(&mut out, &projection)?;
    }
    out.write_all(b"\n").map_err(Error::io)
}

struct Projection<'a> {
    diff: &'a RepositoryDiff,
    options: &'a JsonOptions<'a>,
}

impl Serialize for Projection<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut doc = serializer.serialize_struct("Diff", 14)?;
        let diff = self.diff;
        let opts = self.options;
        doc.serialize_field("schema_version", &2u32)?;
        doc.serialize_field("kind", "diff")?;
        doc.serialize_field(
            "metadata",
            &Metadata {
                tool: "reweave",
                version: env!("CARGO_PKG_VERSION"),
                old: opts.old.label(),
                new: opts.new.label(),
                profile: opts.profile,
                languages: opts.languages,
                grammars: opts.grammars,
                strict: opts.strict,
                policy: "review-v1",
                margin_method: "local endpoints",
            },
        )?;
        let endpoint = |forest, input| Inventory {
            input,
            forest,
            embed: opts.self_contained,
        };
        doc.serialize_field(
            "snapshots",
            &Snapshots {
                old: endpoint(&diff.old, opts.old),
                new: endpoint(&diff.new, opts.new),
            },
        )?;
        doc.serialize_field("matches", &diff.matches)?;
        doc.serialize_field("alternatives", &diff.alternatives)?;
        doc.serialize_field("changes", &diff.changes)?;
        doc.serialize_field("splits", &diff.splits)?;
        doc.serialize_field("consolidations", &diff.consolidations)?;
        doc.serialize_field("comparisons", &diff.comparisons)?;
        let roots = diff
            .root_matches
            .iter()
            .map(|(&old_file, &new_file)| RootPair {
                old_file,
                new_file,
                old_path: diff.old.file(old_file).path.as_str(),
                new_path: diff.new.file(new_file).path.as_str(),
            })
            .collect::<Vec<_>>();
        doc.serialize_field("root_matches", &roots)?;
        doc.serialize_field("coverage", &diff.coverage)?;
        doc.serialize_field("diagnostics", &diff.diagnostics)?;
        doc.serialize_field("different", &diff.has_changes())?;
        doc.end()
    }
}

#[derive(Serialize)]
struct Metadata<'a> {
    tool: &'static str,
    version: &'static str,
    old: &'a str,
    new: &'a str,
    languages: &'a [&'a str],
    grammars: &'a [&'a str],
    profile: &'a str,
    strict: bool,
    policy: &'static str,
    margin_method: &'static str,
}

#[derive(Serialize)]
struct RootPair<'a> {
    old_file: FileId,
    new_file: FileId,
    old_path: &'a str,
    new_path: &'a str,
}

#[derive(Serialize)]
struct Snapshots<'a> {
    old: Inventory<'a>,
    new: Inventory<'a>,
}

struct Inventory<'a> {
    input: &'a Snapshot,
    forest: &'a SourceForest,
    embed: bool,
}

impl Serialize for Inventory<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut snapshot = serializer.serialize_struct("Snapshot", 5)?;
        snapshot.serialize_field("digest", self.input.digest())?;
        snapshot.serialize_field("scope", self.input.scope())?;
        snapshot.serialize_field("files", &Files(self))?;
        snapshot.serialize_field("entities", &Entities(self.forest))?;
        snapshot.serialize_field("diagnostics", self.forest.diagnostics())?;
        snapshot.end()
    }
}

struct Entities<'a>(&'a SourceForest);
impl Serialize for Entities<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut seq = serializer.serialize_seq(Some(self.0.entity_count()))?;
        for (index, entity) in self.0.entities().iter().enumerate() {
            let id = EntityId(index as u32);
            seq.serialize_element(&Declaration {
                id,
                file: self.0.file_of(id),
                entity,
            })?;
        }
        seq.end()
    }
}

#[derive(Serialize)]
struct Declaration<'a> {
    id: EntityId,
    file: FileId,
    #[serde(flatten)]
    entity: &'a Entity,
}

struct Files<'a>(&'a Inventory<'a>);
impl Serialize for Files<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let forest = self.0.forest;
        let mut seq = serializer.serialize_seq(Some(forest.files().len()))?;
        for (index, file) in forest.files().iter().enumerate() {
            let id = FileId(index as u32);
            let text = self.0.embed.then(|| file.text()).flatten();
            let bytes = (self.0.embed && text.is_none()).then_some(&*file.bytes);
            seq.serialize_element(&FileEntry {
                id,
                root: forest.root(id),
                path: file.path.as_str(),
                kind: file.kind.as_str(),
                executable: file.executable,
                len: file.len(),
                hash: blake3::hash(&file.bytes).to_hex().to_string(),
                text,
                binary: bytes.map(|_| true),
                bytes,
            })?;
        }
        seq.end()
    }
}

#[derive(Serialize)]
struct FileEntry<'a> {
    id: FileId,
    root: EntityId,
    path: &'a str,
    kind: &'a str,
    executable: bool,
    len: u64,
    hash: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    binary: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    bytes: Option<&'a [u8]>,
}
