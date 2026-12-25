//! Interpret each query match with its own name, owner and body captures.

use std::collections::BTreeMap;

use reweave_model::{
    ByteRange, EntityCategory, FileId, MatchRole,
    entity::Token,
    forest::{Diagnostic, Severity},
};
use tree_sitter::{Language, Node, Parser, QueryCursor, StreamingIterator};

use super::{extent::*, imports::group_consecutive_imports, tokens::collect_tokens};
use crate::profile::{LanguageProfile, category_from_name};

#[derive(Debug)]
pub(super) struct ParsedFile {
    pub(super) candidates: Vec<Candidate>,
    pub(super) tokens: Vec<Token>,
    pub(super) diagnostics: Vec<ParsedDiagnostic>,
}

#[derive(Debug, Clone)]
pub(super) struct ParsedDiagnostic {
    pub(super) severity: Severity,
    pub(super) message: String,
    pub(super) span: Option<ByteRange>,
}

impl ParsedDiagnostic {
    fn warning(message: impl Into<String>, span: Option<ByteRange>) -> Self {
        Self {
            severity: Severity::Warning,
            message: message.into(),
            span,
        }
    }

    fn error(message: impl Into<String>, span: Option<ByteRange>) -> Self {
        Self {
            severity: Severity::Error,
            message: message.into(),
            span,
        }
    }

    pub(super) fn with_file(self, file: FileId) -> Diagnostic {
        Diagnostic {
            severity: self.severity,
            side: None,
            message: self.message,
            file: Some(file),
            span: self.span,
        }
    }
}

#[derive(Debug, Clone)]
pub(super) struct Candidate {
    pub(super) category: EntityCategory,
    pub(super) role: MatchRole,
    pub(super) syntax_kind: Box<str>,
    pub(super) name: Option<Box<str>>,
    pub(super) name_span: Option<ByteRange>,
    pub(super) owner: Option<Box<str>>,
    pub(super) core: ByteRange,
    pub(super) full: ByteRange,
    pub(super) body: Option<ByteRange>,
}

impl Candidate {
    fn richness(&self) -> (u8, u8, u8) {
        (
            self.body.is_some() as u8,
            self.name.is_some() as u8,
            category_priority(self.category),
        )
    }

    fn merge(&mut self, other: Candidate) {
        let other_richness = other.richness();
        let self_richness = self.richness();
        if self.body.is_none() && other.body.is_some() {
            self.body = other.body;
        }
        if self.name.is_none() {
            self.name = other.name;
            self.name_span = other.name_span;
        }
        if self.owner.is_none() {
            self.owner = other.owner;
        }
        if self.full.len() < other.full.len() {
            self.full = other.full;
        }
        if other_richness > self_richness {
            self.category = other.category;
            self.syntax_kind = other.syntax_kind;
        }
    }
}

fn category_priority(category: EntityCategory) -> u8 {
    match category {
        EntityCategory::Callable => 8,
        EntityCategory::Type => 7,
        EntityCategory::Container => 6,
        EntityCategory::Binding => 5,
        EntityCategory::Macro => 4,
        EntityCategory::Member => 3,
        EntityCategory::Import => 2,
        EntityCategory::Other => 1,
    }
}

pub(super) fn parse_file(
    bytes: &[u8],
    profile: &LanguageProfile,
    grammar: &Language,
) -> ParsedFile {
    let mut diagnostics = Vec::new();
    let mut parser = Parser::new();
    if let Err(error) = parser.set_language(grammar) {
        diagnostics.push(ParsedDiagnostic::error(
            format!("cannot load `{}` grammar: {error}", profile.language),
            None,
        ));
        return ParsedFile {
            candidates: Vec::new(),
            tokens: Vec::new(),
            diagnostics,
        };
    }
    let Some(tree) = parser.parse(bytes, None) else {
        diagnostics.push(ParsedDiagnostic::error(
            "tree-sitter returned no tree",
            None,
        ));
        return ParsedFile {
            candidates: Vec::new(),
            tokens: Vec::new(),
            diagnostics,
        };
    };
    let root_node = tree.root_node();

    let mut candidates: BTreeMap<(u64, u64), Candidate> = BTreeMap::new();
    let mut cursor = QueryCursor::new();
    let mut matches = cursor.matches(profile.query(), root_node, bytes);
    while let Some(query_match) = matches.next() {
        let mut entity_capture: Option<(EntityCategory, Node<'_>)> = None;
        let mut name_node: Option<Node<'_>> = None;
        let mut body_node: Option<Node<'_>> = None;
        let mut owner_node: Option<Node<'_>> = None;

        for capture in query_match.captures() {
            let capture_name = profile.query().capture_names()[capture.index as usize];
            if let Some(category_name) = capture_name.strip_prefix("entity.") {
                if entity_capture.is_none()
                    && let Some(category) = category_from_name(category_name)
                {
                    entity_capture = Some((category, capture.node));
                }
            } else {
                match capture_name {
                    "name" => name_node = Some(capture.node),
                    "body" => body_node = Some(capture.node),
                    "owner" => owner_node = Some(capture.node),
                    _ => {}
                }
            }
        }

        let Some((category, node)) = entity_capture else {
            continue;
        };
        let core = ByteRange::from(node.byte_range());
        if core.is_empty() {
            continue;
        }

        let name_span = name_node.map(|node| ByteRange::from(node.byte_range()));
        let name = name_node.map(|node| text_of(node, bytes).trim().to_string().into_boxed_str());
        let owner = owner_node.map(|node| {
            text_of(node, bytes)
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .into_boxed_str()
        });
        let body = body_node
            .map(|node| ByteRange::from(node.byte_range()))
            .filter(|range| core.contains_range(*range) && !range.is_empty());
        if body_node.is_some() && body.is_none() {
            diagnostics.push(ParsedDiagnostic::warning(
                format!("body capture escaped its `{}` entity", node.kind()),
                Some(core),
            ));
        }

        let (full_start, full_end) = expanded_extent(node, bytes, profile);
        let full_start = line_indent_start(bytes, full_start);
        let full = ByteRange::new(full_start.min(core.start), full_end.max(core.end));

        let role = if is_associated_item(node, profile) {
            MatchRole::ParentLocal
        } else {
            profile.role_for(category)
        };
        let candidate = Candidate {
            category,
            role,
            syntax_kind: node.kind().into(),
            name,
            name_span,
            owner,
            core,
            full,
            body,
        };
        candidates
            .entry((core.start, core.end))
            .and_modify(|existing| existing.merge(candidate.clone()))
            .or_insert(candidate);
    }

    if root_node.has_error() {
        collect_parse_diagnostics(root_node, bytes, &mut diagnostics);
    }

    let mut candidates: Vec<Candidate> = candidates.into_values().collect();
    candidates.sort_by(|a, b| {
        a.full
            .start
            .cmp(&b.full.start)
            .then(b.full.end.cmp(&a.full.end))
            .then(a.core.start.cmp(&b.core.start))
            .then(b.core.end.cmp(&a.core.end))
            .then(a.name.cmp(&b.name))
            .then(a.syntax_kind.cmp(&b.syntax_kind))
    });
    let candidates = group_consecutive_imports(candidates, bytes, profile.import_source);

    let mut tokens = Vec::new();
    collect_tokens(root_node, bytes, profile, &mut tokens);
    tokens.sort_by_key(|token| (token.range.start, token.range.end));

    ParsedFile {
        candidates,
        tokens,
        diagnostics,
    }
}

fn collect_parse_diagnostics(
    root: Node<'_>,
    bytes: &[u8],
    diagnostics: &mut Vec<ParsedDiagnostic>,
) {
    let mut stack = vec![root];
    let mut reported = 0;
    while let Some(node) = stack.pop() {
        if node.is_error() || node.is_missing() {
            if reported < 8 {
                let span = ByteRange::from(node.byte_range());
                let snippet = String::from_utf8_lossy(&bytes[span.as_usize()]);
                let snippet: String = snippet.chars().take(40).collect();
                diagnostics.push(ParsedDiagnostic::warning(
                    format!(
                        "tree-sitter parse error near `{}`",
                        snippet.replace('\n', "\\n")
                    ),
                    Some(span),
                ));
                reported += 1;
            }
            continue;
        }
        for index in 0..node.child_count() {
            if let Some(child) = node.child(index) {
                stack.push(child);
            }
        }
    }
    if reported == 0 {
        diagnostics.push(ParsedDiagnostic::warning(
            "tree-sitter reported a parse error without an explicit error node",
            None,
        ));
    }
}
