//! Entity model and exclusive source ownership.

use serde::{Deserialize, Serialize};

use crate::ids::{ByteRange, EntityId};

/// Broad review category. Syntax kind and matching role are independent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntityCategory {
    /// Function or method.
    Callable,
    /// Type declaration.
    Type,
    /// Module, implementation or other grouping.
    Container,
    /// Named constant or static.
    Binding,
    /// Field, variant or associated declaration.
    Member,
    /// Dependency introduced into scope.
    Import,
    /// Macro definition or invocation.
    Macro,
    /// Profile-specific declaration.
    Other,
}

impl EntityCategory {
    /// Stable review label.
    pub fn as_str(self) -> &'static str {
        match self {
            EntityCategory::Callable => "callable",
            EntityCategory::Type => "type",
            EntityCategory::Container => "container",
            EntityCategory::Binding => "binding",
            EntityCategory::Member => "member",
            EntityCategory::Import => "import",
            EntityCategory::Macro => "macro",
            EntityCategory::Other => "other",
        }
    }
}

/// Whether an entity may participate in repository-wide matching or is
/// initially restricted to a compatible parent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MatchRole {
    /// Eligible for independent relocation.
    Global,
    /// Requires a parent match unless the profile allows relocation.
    ParentLocal,
}

/// The source boundary used for structural analysis and exact review.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct EntityExtent {
    /// The recognized syntax node, before attachment expansion.
    pub core: ByteRange,
    /// Bounding extent including wrappers, attachments and trailing trivia.
    pub full: ByteRange,
    /// Signature region preceding the body, within `core`.
    pub header: Option<ByteRange>,
    /// Body region, within `core`.
    pub body: Option<ByteRange>,
}

/// Ordered source layout with exclusive direct ownership.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum SourcePart {
    /// Original bytes directly owned by this entity.
    Fragment(ByteRange),
    /// Placement of an entity with its own exclusive layout.
    Child(EntityId),
}

/// A review-worthy declaration or container extracted from syntax.
#[derive(Debug, Clone, Serialize)]
pub struct Entity {
    /// Broad kind used for matching and review.
    pub category: EntityCategory,
    /// Permitted matching scope.
    pub role: MatchRole,
    /// Grammar node kind or synthetic root marker.
    pub syntax_kind: Box<str>,
    /// Declared name when available.
    pub name: Option<Box<str>>,
    /// Exact span of the declared name, used for name-erased matching features.
    pub name_span: Option<ByteRange>,
    /// Lexical parent in the source forest.
    pub parent: Option<EntityId>,
    /// Syntactic owner hint, distinct from lexical containment.
    pub owner: Option<Box<str>>,
    /// Source boundaries within the containing file.
    pub extent: EntityExtent,
    /// Direct fragments and child placements in source order.
    pub layout: Vec<SourcePart>,
}

impl Entity {
    /// Whether this entity represents the complete file.
    pub fn is_root(&self) -> bool {
        self.syntax_kind.as_ref() == "<file>"
    }

    /// Direct children in placement order.
    pub fn children(&self) -> impl Iterator<Item = EntityId> + '_ {
        self.layout.iter().filter_map(|part| match part {
            SourcePart::Child(id) => Some(*id),
            SourcePart::Fragment(_) => None,
        })
    }
}

/// Coarse classification of a syntax token, used for matching features only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TokenClass {
    /// Name in the syntax tree.
    Identifier,
    /// Protected literal contents.
    Literal,
    /// Ordinary or documentation comment.
    Comment,
    /// Whitespace inside a macro definition or invocation.
    MacroWhitespace,
    /// Language keyword.
    Keyword,
    /// Punctuation or delimiter.
    Punct,
    /// Unclassified syntax.
    Other,
}

/// A non-overlapping leaf token span in original source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Token {
    /// Original bytes consumed by this token.
    pub range: ByteRange,
    /// Classification supplied by the profile.
    pub class: TokenClass,
}
