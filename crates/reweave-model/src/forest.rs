//! The snapshot-local source forest: files, entities, layouts and tokens.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::{
    entity::{Entity, EntityCategory, EntityExtent, MatchRole, SourcePart, Token},
    ids::{ByteRange, EntityId, FileId, Side},
    path::RepoPath,
    source::SourceFile,
};

/// Language-specific policy metadata carried per file in a source forest.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileSyntax {
    /// Language profile name that parsed this file.
    pub language: Box<str>,
    /// Whether leading whitespace changes block structure or semantics.
    pub significant_indentation: bool,
    /// Characters that carry no standalone meaning on changed container lines
    /// (for example `{`, `}`, `,` in brace-delimited languages).
    pub boundary_chars: Vec<char>,
    /// Tokens ignored when computing intraline emphasis (for example `{`, `}`).
    pub intraline_ignored_tokens: Vec<Box<str>>,
    /// Parent-local member syntax kinds allowed to relocate independently.
    pub relocatable_members: Vec<Box<str>>,
    /// Language-specific comment and doc-comment syntax.
    pub comments: CommentSyntax,
}

/// Language-specific comment syntax carried alongside extracted source files.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CommentSyntax {
    /// Language profile name that produced the comment tokens.
    pub language: Box<str>,
    /// Single-line comment prefixes (for example `//` or `#`).
    pub line_prefixes: Vec<Box<str>>,
    /// Outer documentation line-comment prefixes (for example `///`).
    pub outer_doc_line_prefixes: Vec<Box<str>>,
    /// Inner documentation line-comment prefixes (for example `//!`).
    pub inner_doc_line_prefixes: Vec<Box<str>>,
    /// Outer documentation block-comment prefixes (for example `/**`).
    pub outer_doc_block_prefixes: Vec<Box<str>>,
    /// Inner documentation block-comment prefixes (for example `/*!`).
    pub inner_doc_block_prefixes: Vec<Box<str>>,
    /// Block comment `(open, close)` delimiters (for example `("/*", "*/")`).
    pub block_delimiters: Vec<(Box<str>, Box<str>)>,
}

impl CommentSyntax {
    /// Whether raw comment bytes begin with a configured outer doc prefix.
    pub fn is_outer_doc(&self, bytes: &[u8]) -> bool {
        let trimmed = bytes.trim_ascii_start();
        self.outer_doc_line_prefixes
            .iter()
            .any(|prefix| matches_doc_prefix(trimmed, prefix.as_bytes()))
            || self
                .outer_doc_block_prefixes
                .iter()
                .any(|prefix| self.matches_doc_block_prefix(trimmed, prefix.as_bytes()))
    }

    /// Whether raw comment bytes begin with a configured inner doc prefix.
    pub fn is_inner_doc(&self, bytes: &[u8]) -> bool {
        let trimmed = bytes.trim_ascii_start();
        self.inner_doc_line_prefixes
            .iter()
            .any(|prefix| matches_doc_prefix(trimmed, prefix.as_bytes()))
            || self
                .inner_doc_block_prefixes
                .iter()
                .any(|prefix| self.matches_doc_block_prefix(trimmed, prefix.as_bytes()))
    }

    /// Whether raw comment bytes are an outer or inner doc line comment.
    pub fn is_doc_line(&self, bytes: &[u8]) -> bool {
        let trimmed = bytes.trim_ascii_start();
        self.outer_doc_line_prefixes
            .iter()
            .chain(self.inner_doc_line_prefixes.iter())
            .any(|prefix| matches_doc_prefix(trimmed, prefix.as_bytes()))
    }

    /// Whether raw comment bytes begin with a configured line-comment prefix.
    pub fn is_line_comment(&self, bytes: &[u8]) -> bool {
        let trimmed = bytes.trim_ascii_start();
        self.line_prefixes
            .iter()
            .any(|prefix| trimmed.starts_with(prefix.as_bytes()))
    }

    /// Strip the longest matching line or doc-line prefix for this language.
    pub fn strip_line_comment<'a>(&self, line: &'a str) -> &'a str {
        for prefix in self
            .outer_doc_line_prefixes
            .iter()
            .chain(self.inner_doc_line_prefixes.iter())
        {
            if matches_doc_prefix(line.as_bytes(), prefix.as_bytes()) {
                return line[prefix.len()..].trim();
            }
        }
        for prefix in &self.line_prefixes {
            if let Some(rest) = line.strip_prefix(prefix.as_ref()) {
                return rest.trim();
            }
        }
        line.trim()
    }

    /// Strip configured doc-block or ordinary block delimiters for this language.
    pub fn strip_block_comment<'a>(&self, text: &'a str) -> &'a str {
        for prefix in self
            .outer_doc_block_prefixes
            .iter()
            .chain(self.inner_doc_block_prefixes.iter())
        {
            if self.matches_doc_block_prefix(text.as_bytes(), prefix.as_bytes()) {
                let inner = &text[prefix.len()..];
                return self.strip_block_suffix(inner).trim();
            }
        }
        for (open, close) in &self.block_delimiters {
            if let Some(rest) = text.strip_prefix(open.as_ref()) {
                return rest.strip_suffix(close.as_ref()).unwrap_or(rest).trim();
            }
        }
        text.trim()
    }

    fn matches_doc_block_prefix(&self, text: &[u8], prefix: &[u8]) -> bool {
        if !matches_doc_prefix(text, prefix) {
            return false;
        }
        for (open, close) in &self.block_delimiters {
            if text.starts_with(open.as_bytes())
                && text.ends_with(close.as_bytes())
                && text.len() < prefix.len() + close.len()
            {
                return false;
            }
        }
        true
    }

    fn strip_block_suffix<'a>(&self, text: &'a str) -> &'a str {
        for (_, close) in &self.block_delimiters {
            if let Some(stripped) = text.strip_suffix(close.as_ref()) {
                return stripped;
            }
        }
        text
    }
}

fn matches_doc_prefix(text: &[u8], prefix: &[u8]) -> bool {
    if !text.starts_with(prefix) {
        return false;
    }
    if let Some(&last) = prefix.last()
        && matches!(last, b'/' | b'*')
        && text.get(prefix.len()) == Some(&last)
    {
        return false;
    }
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
/// Diagnostic importance.
pub enum Severity {
    /// A violated analysis requirement.
    Error,
    /// A limitation on interpretation.
    Warning,
    /// Additional context.
    Info,
}

#[derive(Debug, Clone, Serialize)]
/// Finding associated with an optional file and source range.
pub struct Diagnostic {
    /// Importance of this finding.
    pub severity: Severity,
    /// Human-readable explanation.
    pub message: String,
    /// Snapshot owning this file ID in a two-tree report.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub side: Option<Side>,
    /// Affected file when known.
    pub file: Option<FileId>,
    /// Affected range in the file.
    pub span: Option<ByteRange>,
}

impl Diagnostic {
    /// Bind a snapshot-local finding to the corresponding comparison input.
    pub fn on(mut self, side: Side) -> Self {
        self.side = Some(side);
        self
    }

    /// Record an analysis limitation.
    pub fn warning(
        message: impl Into<String>,
        file: Option<FileId>,
        span: Option<ByteRange>,
    ) -> Self {
        Self {
            severity: Severity::Warning,
            message: message.into(),
            side: None,
            file,
            span,
        }
    }

    /// Record a contextual note.
    pub fn info(message: impl Into<String>, file: Option<FileId>, span: Option<ByteRange>) -> Self {
        Self {
            severity: Severity::Info,
            message: message.into(),
            side: None,
            file,
            span,
        }
    }
}

/// One snapshot's complete structural model.
#[derive(Debug, Clone)]
pub struct SourceForest {
    files: Vec<SourceFile>,
    by_path: BTreeMap<RepoPath, FileId>,
    roots: Vec<EntityId>,
    entities: Vec<Entity>,
    entity_files: Vec<FileId>,
    tokens: Vec<Vec<Token>>,
    file_syntax: Vec<Option<FileSyntax>>,
    diagnostics: Vec<Diagnostic>,
}

impl SourceForest {
    /// Builds a forest from already extracted data. `roots` is parallel to
    /// `files`; `tokens` is also parallel to `files`.
    pub fn new(
        files: Vec<SourceFile>,
        roots: Vec<EntityId>,
        entities: Vec<Entity>,
        tokens: Vec<Vec<Token>>,
        diagnostics: Vec<Diagnostic>,
    ) -> Self {
        assert_eq!(files.len(), roots.len(), "one root per file");
        assert_eq!(files.len(), tokens.len(), "one token stream per file");
        let mut by_path = BTreeMap::new();
        for (index, file) in files.iter().enumerate() {
            by_path.insert(file.path.clone(), FileId(index as u32));
        }
        let file_syntax = vec![None; files.len()];
        let mut forest = Self {
            files,
            by_path,
            roots,
            entities,
            entity_files: Vec::new(),
            tokens,
            file_syntax,
            diagnostics,
        };
        forest.entity_files = vec![FileId(0); forest.entities.len()];
        let mut visited = vec![false; forest.entities.len()];
        for (index, &root) in forest.roots.iter().enumerate() {
            let mut pending = vec![root];
            while let Some(id) = pending.pop() {
                let slot = id.0 as usize;
                // Leave malformed slots to the verifier, including cycles.
                if slot >= visited.len() || visited[slot] {
                    continue;
                }
                visited[slot] = true;
                forest.entity_files[slot] = FileId(index as u32);
                pending.extend(forest.entities[slot].children());
            }
        }
        forest
    }

    /// Input inventory in file ID order.
    pub fn files(&self) -> &[SourceFile] {
        &self.files
    }

    /// Resolve a snapshot-local file ID.
    pub fn file(&self, id: FileId) -> &SourceFile {
        &self.files[id.0 as usize]
    }

    /// Resolve a repository path within this snapshot.
    pub fn file_by_path(&self, path: &RepoPath) -> Option<FileId> {
        self.by_path.get(path).copied()
    }

    /// Synthetic entity covering the whole file.
    pub fn root(&self, file: FileId) -> EntityId {
        self.roots[file.0 as usize]
    }

    /// Containing file of a declaration.
    pub fn file_of(&self, entity: EntityId) -> FileId {
        self.entity_files[entity.0 as usize]
    }

    /// All entities including file roots in ID order.
    pub fn entities(&self) -> &[Entity] {
        &self.entities
    }

    /// Resolve a local entity ID.
    pub fn entity(&self, id: EntityId) -> &Entity {
        &self.entities[id.0 as usize]
    }

    /// Access a declaration while constructing or testing a layout.
    pub fn entity_mut(&mut self, id: EntityId) -> &mut Entity {
        &mut self.entities[id.0 as usize]
    }

    /// Number of entities including file roots.
    pub fn entity_count(&self) -> usize {
        self.entities.len()
    }

    /// Attach per-file language policy metadata parallel to `files`.
    pub fn with_file_syntax(mut self, file_syntax: Vec<Option<FileSyntax>>) -> Self {
        assert_eq!(
            self.files.len(),
            file_syntax.len(),
            "one file syntax slot per file"
        );
        self.file_syntax = file_syntax;
        self
    }

    /// Language policy rules for a parsed file, if a language profile applied.
    pub fn file_syntax(&self, file: FileId) -> Option<&FileSyntax> {
        self.file_syntax.get(file.0 as usize)?.as_ref()
    }

    /// Comment syntax rules for a parsed file, if a language profile applied.
    pub fn comment_syntax(&self, file: FileId) -> Option<&CommentSyntax> {
        self.file_syntax(file).map(|syntax| &syntax.comments)
    }

    /// Whether an unmatched parent-local entity may relocate independently
    /// according to its file's language profile.
    pub fn allows_relocation(&self, entity: EntityId) -> bool {
        let file = self.file_of(entity);
        let syntax_kind = self.entity(entity).syntax_kind.as_ref();
        self.file_syntax(file).is_some_and(|syntax| {
            syntax
                .relocatable_members
                .iter()
                .any(|kind| kind.as_ref() == syntax_kind)
        })
    }

    /// Extracted tokens in source order.
    pub fn tokens(&self, file: FileId) -> &[Token] {
        &self.tokens[file.0 as usize]
    }

    /// Findings from extraction and verification.
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }

    /// Append or update findings during extraction.
    pub fn diagnostics_mut(&mut self) -> &mut Vec<Diagnostic> {
        &mut self.diagnostics
    }

    /// Direct child placements in order.
    pub fn children(&self, entity: EntityId) -> impl Iterator<Item = EntityId> + '_ {
        self.entities[entity.0 as usize].children()
    }

    /// Enclosing declaration or file root.
    pub fn parent(&self, entity: EntityId) -> Option<EntityId> {
        self.entities[entity.0 as usize].parent
    }

    /// Original bytes for a range in one file.
    pub fn source(&self, file: FileId, range: ByteRange) -> &[u8] {
        &self.file(file).bytes[range.as_usize()]
    }

    /// Read a range as UTF-8 with a placeholder for invalid text.
    pub fn source_text(&self, file: FileId, range: ByteRange) -> &str {
        std::str::from_utf8(self.source(file, range)).unwrap_or("<non-utf8>")
    }

    /// Full original source including attachments.
    pub fn entity_source(&self, entity: EntityId) -> &[u8] {
        let file = self.file_of(entity);
        self.source(file, self.entity(entity).extent.full)
    }

    /// Name of the declaration when available.
    pub fn entity_name(&self, entity: EntityId) -> Option<&str> {
        self.entity(entity).name.as_deref()
    }

    /// Source fragments owned directly by an entity, in source order.
    pub fn owned_fragments(&self, entity: EntityId) -> impl Iterator<Item = ByteRange> + '_ {
        self.entity(entity)
            .layout
            .iter()
            .filter_map(|part| match part {
                SourcePart::Fragment(range) => Some(*range),
                SourcePart::Child(_) => None,
            })
    }

    /// Directly owned gaps between children. The returned slice has one entry
    /// per child boundary (`children + 1`); `None` means an empty gap.
    pub fn inner_gaps(&self, entity: EntityId) -> Vec<Option<ByteRange>> {
        let mut gaps = Vec::new();
        let mut pending: Option<ByteRange> = None;
        for part in &self.entity(entity).layout {
            match part {
                SourcePart::Fragment(range) => {
                    debug_assert!(!range.is_empty(), "empty fragments are not stored");
                    if let Some(previous) = pending {
                        debug_assert_eq!(
                            previous.end, range.start,
                            "fragments in one gap are contiguous"
                        );
                        pending = Some(ByteRange::new(previous.start, range.end));
                    } else {
                        pending = Some(*range);
                    }
                }
                SourcePart::Child(_) => {
                    gaps.push(pending.take());
                }
            }
        }
        gaps.push(pending.take());
        gaps
    }

    /// Recursively reconstructs one file from exact fragments.
    pub fn reconstruct(&self, file: FileId) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.file(file).bytes.len());
        self.append_entity(file, self.root(file), &mut out);
        out
    }

    fn append_entity(&self, file: FileId, entity: EntityId, out: &mut Vec<u8>) {
        for part in &self.entity(entity).layout {
            match part {
                SourcePart::Fragment(range) => out.extend_from_slice(self.source(file, *range)),
                SourcePart::Child(child) => self.append_entity(file, *child, out),
            }
        }
    }

    /// Depth-first count of entities below `entity`, excluding itself.
    pub fn descendant_count(&self, entity: EntityId) -> usize {
        let mut count = 0;
        let mut stack: Vec<EntityId> = self.children(entity).collect();
        while let Some(current) = stack.pop() {
            count += 1;
            stack.extend(self.children(current));
        }
        count
    }

    /// Tests whether `ancestor` lexically contains `entity`.
    pub fn is_ancestor(&self, ancestor: EntityId, entity: EntityId) -> bool {
        let mut current = self.parent(entity);
        while let Some(parent) = current {
            if parent == ancestor {
                return true;
            }
            current = self.parent(parent);
        }
        false
    }
}

/// A synthetic file root covering the exact file bytes.
pub fn file_root(_file: FileId, len: u64) -> Entity {
    Entity {
        category: EntityCategory::Container,
        role: MatchRole::Global,
        syntax_kind: "<file>".into(),
        name: None,
        name_span: None,
        parent: None,
        owner: None,
        extent: EntityExtent {
            core: ByteRange::new(0, len),
            full: ByteRange::new(0, len),
            header: None,
            body: None,
        },
        layout: if len == 0 {
            Vec::new()
        } else {
            vec![SourcePart::Fragment(ByteRange::new(0, len))]
        },
    }
}

/// Byte starts of every line, including one past the final newline.
pub fn line_starts(bytes: &[u8]) -> Vec<u64> {
    let mut starts = vec![0];
    for (index, byte) in bytes.iter().enumerate() {
        if *byte == b'\n' {
            starts.push(index as u64 + 1);
        }
    }
    starts
}
