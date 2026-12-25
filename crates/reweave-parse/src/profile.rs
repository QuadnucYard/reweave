//! Declarative language profiles.
//!
//! A profile is configuration, not executable code: a Tree-sitter query plus
//! typed extent and role policies. Profiles are validated when loaded.

use std::fmt;

use reweave_model::{CommentSyntax, EntityCategory, FileSyntax, MatchRole, RepoPath};
use serde::Deserialize;
use tree_sitter::{Language, Query};

#[derive(Debug)]
/// A bundled profile could not be validated.
pub enum ProfileError {
    /// Malformed configuration.
    Toml(String),
    /// The grammar rejected the entity query.
    Query(String),
    /// Unsupported configuration version.
    UnsupportedSchema(u32),
    /// Inconsistent profile rules.
    Invalid(String),
    /// Unrecognized query binding.
    UnknownCapture(String),
}

impl fmt::Display for ProfileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProfileError::Toml(message) => write!(f, "invalid profile TOML: {message}"),
            ProfileError::Query(message) => write!(f, "invalid entity query: {message}"),
            ProfileError::UnsupportedSchema(version) => {
                write!(f, "unsupported profile schema version {version}")
            }
            ProfileError::Invalid(message) => write!(f, "invalid profile: {message}"),
            ProfileError::UnknownCapture(name) => {
                write!(f, "unknown query capture `{name}`")
            }
        }
    }
}

impl std::error::Error for ProfileError {}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfileFile {
    schema_version: u32,
    language: String,
    grammar: String,
    extensions: Vec<String>,
    entities: EntitiesSection,
    extent: Option<ExtentSection>,
    roles: Option<RolesSection>,
    matching: Option<MatchingSection>,
    tokens: Option<TokensSection>,
    formatting: Option<FormattingSection>,
    imports: Option<ImportsSection>,
    comments: Option<CommentsSection>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct EntitiesSection {
    query: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ExtentSection {
    #[serde(default)]
    preceding_attachments: Vec<String>,
    #[serde(default)]
    wrapper_rules: Vec<WrapperRule>,
    #[serde(default)]
    preceding_doc_comments: bool,
    #[serde(default)]
    trailing_same_line_comment: bool,
}

/// Structural rule describing when an enclosing node wraps a declaration.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WrapperRule {
    /// Enclosing node kind.
    pub kind: String,
    /// Optional named field that must point directly to the wrapped entity.
    #[serde(default)]
    pub field: Option<String>,
    /// Fields that must be absent on the enclosing node.
    #[serde(default)]
    pub absent_fields: Vec<String>,
    /// Require the wrapped entity to be the enclosing node's sole named child.
    #[serde(default)]
    pub single_named_child: bool,
}

/// Structural rule marking nested declarations as parent-local members.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssociatedItemRule {
    /// Candidate node kinds treated as parent-local.
    pub kinds: Vec<String>,
    /// Immediate enclosing list/body node kind.
    pub parent: String,
    /// Grandparent container node kinds that own the member.
    pub containers: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RolesSection {
    #[serde(default)]
    parent_local: Vec<String>,
    #[serde(default)]
    associated_items: Vec<AssociatedItemRule>,
    #[serde(default)]
    relocatable_members: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct MatchingSection {
    #[serde(default)]
    ignored_node_kinds: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct TokensSection {
    #[serde(default)]
    comment_kinds: Vec<String>,
    #[serde(default)]
    identifier_kinds: Vec<String>,
    #[serde(default)]
    literal_kinds: Vec<String>,
    #[serde(default)]
    atomic_literal_kinds: Vec<String>,
    #[serde(default)]
    macro_kinds: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct FormattingSection {
    #[serde(default)]
    significant_indentation: bool,
    #[serde(default)]
    boundary_chars: Vec<String>,
    #[serde(default)]
    intraline_ignored_tokens: Vec<String>,
}

/// Strategy used to extract the grouping source key from an import statement.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImportSourceKind {
    /// Do not extract a grouping source key.
    #[default]
    None,
    /// First path segment after `use` (and optional leading `::`).
    RustUse,
    /// First quoted string literal (single or double quotes).
    Quoted,
    /// Top-level module name after `import` or `from` (keeping leading dots).
    PythonModule,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct ImportsSection {
    #[serde(default)]
    source: ImportSourceKind,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct CommentsSection {
    #[serde(default)]
    line_prefixes: Vec<String>,
    #[serde(default)]
    outer_doc_line_prefixes: Vec<String>,
    #[serde(default)]
    inner_doc_line_prefixes: Vec<String>,
    #[serde(default)]
    outer_doc_block_prefixes: Vec<String>,
    #[serde(default)]
    inner_doc_block_prefixes: Vec<String>,
    #[serde(default)]
    block_delimiters: Vec<[String; 2]>,
}

/// A validated, compiled language profile.
#[derive(Debug)]
pub struct LanguageProfile {
    /// Language name.
    pub language: String,
    /// Expected grammar release.
    pub grammar_version: String,
    /// Recognized suffixes.
    pub extensions: Vec<String>,
    /// Syntax nodes attached before a declaration.
    pub preceding_attachments: Vec<String>,
    /// Rules for enclosing nodes included in an entity's full extent while
    /// preserving the inner declaration's syntax kind and core span.
    pub wrapper_rules: Vec<WrapperRule>,
    /// Whether outer docs follow their item.
    pub preceding_doc_comments: bool,
    /// Whether to include a trailing comment.
    pub trailing_same_line_comment: bool,
    /// Categories matched within an enclosing declaration.
    pub parent_local: Vec<EntityCategory>,
    /// Nested declaration rules that force `ParentLocal` matching.
    pub associated_items: Vec<AssociatedItemRule>,
    /// Syntax node kinds omitted from matching token features while remaining
    /// part of exact source and local comparisons.
    pub ignored_node_kinds: Vec<String>,
    /// Syntax node kinds classified as comments.
    pub comment_kinds: Vec<String>,
    /// Syntax node kinds classified as identifiers.
    pub identifier_kinds: Vec<String>,
    /// Syntax node kinds classified as literals.
    pub literal_kinds: Vec<String>,
    /// Literal node kinds emitted atomically without descending into children.
    pub atomic_literal_kinds: Vec<String>,
    /// Syntax node kinds whose child gaps preserve macro whitespace.
    pub macro_kinds: Vec<String>,
    /// Strategy for extracting import grouping keys.
    pub import_source: ImportSourceKind,
    /// Language policy metadata propagated into extracted `SourceForest` files.
    pub file_syntax: FileSyntax,
    pub(crate) fingerprint: [u8; 32],
    grammar: Language,
    query: Query,
}

impl LanguageProfile {
    /// Digest covering configuration and query bytes.
    pub fn fingerprint(&self) -> String {
        blake3::Hash::from_bytes(self.fingerprint)
            .to_hex()
            .to_string()
    }

    /// Compiles a profile from declarative sources.
    fn from_parts(
        toml_source: &str,
        query_source: &str,
        grammar: &Language,
        expected_grammar_version: &str,
    ) -> Result<Self, ProfileError> {
        let file: ProfileFile =
            toml::from_str(toml_source).map_err(|error| ProfileError::Toml(error.to_string()))?;
        if file.schema_version != 1 {
            return Err(ProfileError::UnsupportedSchema(file.schema_version));
        }
        if file.language.trim().is_empty() {
            return Err(ProfileError::Invalid("empty language name".into()));
        }
        if file.entities.query.trim().is_empty() {
            return Err(ProfileError::Invalid("empty entity query path".into()));
        }
        if file.extensions.is_empty() || file.extensions.iter().any(|ext| ext.is_empty()) {
            return Err(ProfileError::Invalid(
                "profile must declare non-empty extensions".into(),
            ));
        }
        if file.grammar != expected_grammar_version {
            return Err(ProfileError::Invalid(format!(
                "profile targets `{}` but the linked grammar is `{expected_grammar_version}`",
                file.grammar
            )));
        }

        let query = Query::new(grammar, query_source)
            .map_err(|error| ProfileError::Query(error.to_string()))?;
        let mut has_entity = false;
        for capture in query.capture_names() {
            if *capture == "name" || *capture == "body" || *capture == "owner" {
                continue;
            }
            if let Some(category) = capture.strip_prefix("entity.") {
                category_from_name(category)
                    .ok_or_else(|| ProfileError::UnknownCapture((*capture).into()))?;
                has_entity = true;
                continue;
            }
            return Err(ProfileError::UnknownCapture((*capture).into()));
        }
        if !has_entity {
            return Err(ProfileError::Invalid(
                "query declares no entity captures".into(),
            ));
        }

        let extent = file.extent.unwrap_or(ExtentSection {
            preceding_attachments: Vec::new(),
            wrapper_rules: Vec::new(),
            preceding_doc_comments: false,
            trailing_same_line_comment: false,
        });
        if extent.wrapper_rules.iter().any(|rule| {
            rule.kind.is_empty()
                || rule.field.as_deref().is_some_and(str::is_empty)
                || rule.absent_fields.iter().any(String::is_empty)
        }) {
            return Err(ProfileError::Invalid(
                "wrapper rules must use non-empty node kinds and field names".into(),
            ));
        }
        let mut parent_local = Vec::new();
        let mut associated_items = Vec::new();
        let mut relocatable_members = Vec::new();
        if let Some(roles) = file.roles {
            for name in roles.parent_local {
                let category = category_from_name(&name).ok_or_else(|| {
                    ProfileError::Invalid(format!("unknown parent-local category `{name}`"))
                })?;
                parent_local.push(category);
            }
            if roles.associated_items.iter().any(|rule| {
                rule.kinds.is_empty()
                    || rule.kinds.iter().any(String::is_empty)
                    || rule.parent.is_empty()
                    || rule.containers.is_empty()
                    || rule.containers.iter().any(String::is_empty)
            }) {
                return Err(ProfileError::Invalid(
                    "associated item rules must declare non-empty kinds, parent, and containers"
                        .into(),
                ));
            }
            if roles.relocatable_members.iter().any(String::is_empty) {
                return Err(ProfileError::Invalid(
                    "relocatable member kinds must be non-empty".into(),
                ));
            }
            associated_items = roles.associated_items;
            relocatable_members = roles.relocatable_members;
        }
        let ignored_node_kinds = file
            .matching
            .map(|matching| matching.ignored_node_kinds)
            .unwrap_or_default();
        if ignored_node_kinds.iter().any(|kind| kind.is_empty()) {
            return Err(ProfileError::Invalid(
                "matching ignored node kinds must be non-empty".into(),
            ));
        }
        let tokens = file.tokens.unwrap_or_default();
        if tokens
            .comment_kinds
            .iter()
            .chain(tokens.identifier_kinds.iter())
            .chain(tokens.literal_kinds.iter())
            .chain(tokens.atomic_literal_kinds.iter())
            .chain(tokens.macro_kinds.iter())
            .any(String::is_empty)
        {
            return Err(ProfileError::Invalid(
                "token node kinds must be non-empty".into(),
            ));
        }
        let formatting = file.formatting.unwrap_or_default();
        let mut boundary_chars = Vec::with_capacity(formatting.boundary_chars.len());
        for entry in formatting.boundary_chars {
            let mut chars = entry.chars();
            let (Some(ch), None) = (chars.next(), chars.next()) else {
                return Err(ProfileError::Invalid(format!(
                    "boundary char `{entry}` must be a single character"
                )));
            };
            boundary_chars.push(ch);
        }
        if formatting
            .intraline_ignored_tokens
            .iter()
            .any(String::is_empty)
        {
            return Err(ProfileError::Invalid(
                "intraline ignored tokens must be non-empty".into(),
            ));
        }

        let comments_section = file.comments.unwrap_or_default();
        if comments_section
            .line_prefixes
            .iter()
            .chain(comments_section.outer_doc_line_prefixes.iter())
            .chain(comments_section.inner_doc_line_prefixes.iter())
            .chain(comments_section.outer_doc_block_prefixes.iter())
            .chain(comments_section.inner_doc_block_prefixes.iter())
            .any(|prefix| prefix.is_empty())
            || comments_section
                .block_delimiters
                .iter()
                .any(|[open, close]| open.is_empty() || close.is_empty())
        {
            return Err(ProfileError::Invalid(
                "comment prefixes and delimiters must be non-empty".into(),
            ));
        }
        let comments = CommentSyntax {
            language: file.language.clone().into_boxed_str(),
            line_prefixes: comments_section
                .line_prefixes
                .into_iter()
                .map(String::into_boxed_str)
                .collect(),
            outer_doc_line_prefixes: comments_section
                .outer_doc_line_prefixes
                .into_iter()
                .map(String::into_boxed_str)
                .collect(),
            inner_doc_line_prefixes: comments_section
                .inner_doc_line_prefixes
                .into_iter()
                .map(String::into_boxed_str)
                .collect(),
            outer_doc_block_prefixes: comments_section
                .outer_doc_block_prefixes
                .into_iter()
                .map(String::into_boxed_str)
                .collect(),
            inner_doc_block_prefixes: comments_section
                .inner_doc_block_prefixes
                .into_iter()
                .map(String::into_boxed_str)
                .collect(),
            block_delimiters: comments_section
                .block_delimiters
                .into_iter()
                .map(|[open, close]| (open.into_boxed_str(), close.into_boxed_str()))
                .collect(),
        };

        let imports = file.imports.unwrap_or_default();
        let file_syntax = FileSyntax {
            language: file.language.clone().into_boxed_str(),
            significant_indentation: formatting.significant_indentation,
            boundary_chars,
            intraline_ignored_tokens: formatting
                .intraline_ignored_tokens
                .into_iter()
                .map(String::into_boxed_str)
                .collect(),
            relocatable_members: relocatable_members
                .iter()
                .cloned()
                .map(String::into_boxed_str)
                .collect(),
            comments,
        };

        let mut digest = blake3::Hasher::new_derive_key("reweave profile v1");
        digest
            .update(toml_source.as_bytes())
            .update(&[0])
            .update(query_source.as_bytes());
        Ok(Self {
            fingerprint: *digest.finalize().as_bytes(),
            language: file.language,
            grammar_version: file.grammar,
            extensions: file.extensions,
            preceding_attachments: extent.preceding_attachments,
            wrapper_rules: extent.wrapper_rules,
            preceding_doc_comments: extent.preceding_doc_comments,
            trailing_same_line_comment: extent.trailing_same_line_comment,
            parent_local,
            associated_items,
            ignored_node_kinds,
            comment_kinds: tokens.comment_kinds,
            identifier_kinds: tokens.identifier_kinds,
            literal_kinds: tokens.literal_kinds,
            atomic_literal_kinds: tokens.atomic_literal_kinds,
            macro_kinds: tokens.macro_kinds,
            import_source: imports.source,
            file_syntax,
            grammar: grammar.clone(),
            query,
        })
    }

    pub(crate) fn query(&self) -> &Query {
        &self.query
    }

    pub(crate) fn grammar(&self) -> &Language {
        &self.grammar
    }

    /// Matching scope for this declaration category.
    pub fn role_for(&self, category: EntityCategory) -> MatchRole {
        if self.parent_local.contains(&category) {
            MatchRole::ParentLocal
        } else {
            MatchRole::Global
        }
    }
}

pub(crate) fn category_from_name(name: &str) -> Option<EntityCategory> {
    Some(match name {
        "callable" => EntityCategory::Callable,
        "type" => EntityCategory::Type,
        "container" => EntityCategory::Container,
        "binding" => EntityCategory::Binding,
        "member" => EntityCategory::Member,
        "import" => EntityCategory::Import,
        "macro" => EntityCategory::Macro,
        "other" => EntityCategory::Other,
        _ => return None,
    })
}

/// The profiles available to the engine, loaded from bundled declarations.
#[derive(Debug, Default)]
pub struct ProfileSet {
    profiles: Vec<LanguageProfile>,
}

impl ProfileSet {
    /// Compile all bundled language profiles.
    pub fn builtin() -> Result<Self, ProfileError> {
        let mut set = Self::default();
        set.add(LanguageProfile::from_parts(
            include_str!("../languages/rust/language.toml"),
            include_str!("../languages/rust/entities.scm"),
            &tree_sitter_rust::LANGUAGE.into(),
            "tree-sitter-rust 0.24",
        )?)?;
        set.add(LanguageProfile::from_parts(
            include_str!("../languages/javascript/language.toml"),
            include_str!("../languages/javascript/entities.scm"),
            &tree_sitter_javascript::LANGUAGE.into(),
            "tree-sitter-javascript 0.25",
        )?)?;
        set.add(LanguageProfile::from_parts(
            include_str!("../languages/typescript/language.toml"),
            include_str!("../languages/typescript/entities.scm"),
            &tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
            "tree-sitter-typescript 0.23",
        )?)?;
        set.add(LanguageProfile::from_parts(
            include_str!("../languages/tsx/language.toml"),
            include_str!("../languages/tsx/entities.scm"),
            &tree_sitter_typescript::LANGUAGE_TSX.into(),
            "tree-sitter-typescript 0.23",
        )?)?;
        set.add(LanguageProfile::from_parts(
            include_str!("../languages/python/language.toml"),
            include_str!("../languages/python/entities.scm"),
            &tree_sitter_python::LANGUAGE.into(),
            "tree-sitter-python 0.25",
        )?)?;
        set.add(LanguageProfile::from_parts(
            include_str!("../languages/typst/language.toml"),
            include_str!("../languages/typst/entities.scm"),
            &tree_sitter_typst::LANGUAGE.into(),
            "tree-sitter-typst 0.1",
        )?)?;
        Ok(set)
    }

    fn add(&mut self, profile: LanguageProfile) -> Result<(), ProfileError> {
        if self
            .profiles
            .iter()
            .any(|existing| existing.language == profile.language)
        {
            return Err(ProfileError::Invalid(format!(
                "profile for language `{}` already registered",
                profile.language
            )));
        }
        self.profiles.push(profile);
        Ok(())
    }

    /// Iterate over registered language profiles.
    pub fn languages(&self) -> impl Iterator<Item = &LanguageProfile> {
        self.profiles.iter()
    }

    /// Select the profile by filename extension.
    pub fn profile_for_path(&self, path: &RepoPath) -> Option<&LanguageProfile> {
        let extension = path.extension()?;
        self.profiles
            .iter()
            .find(|profile| profile.extensions.iter().any(|ext| ext == extension))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_profile_compiles() {
        let set = ProfileSet::builtin().unwrap();
        let profile = set
            .profile_for_path(&RepoPath::new("src/parser.rs").unwrap())
            .unwrap();
        assert_eq!(profile.language, "rust");
        assert!(profile.preceding_doc_comments);
        assert_eq!(profile.ignored_node_kinds, ["visibility_modifier"]);
        for (path, expected) in [
            ("src/app.js", "javascript"),
            ("src/app.mjs", "javascript"),
            ("src/app.cjs", "javascript"),
            ("src/app.jsx", "javascript"),
            ("src/app.ts", "typescript"),
            ("src/app.mts", "typescript"),
            ("src/app.cts", "typescript"),
            ("src/app.tsx", "tsx"),
            ("src/app.py", "python"),
            ("src/app.pyi", "python"),
            ("docs/paper.typ", "typst"),
        ] {
            let profile = set
                .profile_for_path(&RepoPath::new(path).unwrap())
                .unwrap_or_else(|| panic!("expected profile for {path}"));
            assert_eq!(profile.language, expected, "{path}");
        }
        assert!(
            set.profile_for_path(&RepoPath::new("README.md").unwrap())
                .is_none()
        );
    }

    #[test]
    fn unknown_capture_is_rejected() {
        let toml = r#"
schema_version = 1
language = "rust"
grammar = "tree-sitter-rust 0.24"
extensions = ["rs"]
[entities]
query = "entities.scm"
"#;
        let error = LanguageProfile::from_parts(
            toml,
            "(identifier) @mystery",
            &tree_sitter_rust::LANGUAGE.into(),
            "tree-sitter-rust 0.24",
        )
        .unwrap_err();
        assert!(matches!(error, ProfileError::UnknownCapture(_)));
    }
}
