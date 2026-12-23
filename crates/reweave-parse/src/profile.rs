//! Declarative language profiles.
//!
//! A profile is configuration, not executable code: a Tree-sitter query plus
//! typed extent and role policies. Profiles are validated when loaded.

use std::fmt;

use reweave_model::{EntityCategory, MatchRole, RepoPath};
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
    preceding_doc_comments: bool,
    #[serde(default)]
    trailing_same_line_comment: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RolesSection {
    #[serde(default)]
    parent_local: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct MatchingSection {
    #[serde(default)]
    ignored_node_kinds: Vec<String>,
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
    /// Whether outer docs follow their item.
    pub preceding_doc_comments: bool,
    /// Whether to include a trailing comment.
    pub trailing_same_line_comment: bool,
    /// Categories matched within an enclosing declaration.
    pub parent_local: Vec<EntityCategory>,
    /// Syntax node kinds omitted from matching token features while remaining
    /// part of exact source and local comparisons.
    pub ignored_node_kinds: Vec<String>,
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
            preceding_doc_comments: false,
            trailing_same_line_comment: false,
        });
        let mut parent_local = Vec::new();
        if let Some(roles) = file.roles {
            for name in roles.parent_local {
                let category = category_from_name(&name).ok_or_else(|| {
                    ProfileError::Invalid(format!("unknown parent-local category `{name}`"))
                })?;
                parent_local.push(category);
            }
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
            preceding_doc_comments: extent.preceding_doc_comments,
            trailing_same_line_comment: extent.trailing_same_line_comment,
            parent_local,
            ignored_node_kinds,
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
    /// Compile the bundled Rust profile.
    pub fn builtin() -> Result<Self, ProfileError> {
        let mut set = Self::default();
        set.add(LanguageProfile::from_parts(
            include_str!("../languages/rust/language.toml"),
            include_str!("../languages/rust/entities.scm"),
            &tree_sitter_rust::LANGUAGE.into(),
            "tree-sitter-rust 0.24",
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

/// Whether an unmatched parent-local declaration can continue independently.
/// Only named fields have this exception in the bundled grammar.
pub fn allows_relocation(syntax: &str) -> bool {
    syntax == "field_declaration"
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
