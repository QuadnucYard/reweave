//! Global primary correspondence and competing evidence.

use serde::Serialize;

use crate::{EntityId, MatchId};

/// How the continuing children of a file or container are distributed.
#[derive(Debug, Clone, Serialize)]
pub struct Distribution {
    /// Original parent for a split or new parent for a consolidation.
    pub parent: EntityId,
    /// Number of independent continuations, counting each subtree once.
    pub total: usize,
    /// Contributions in opposite-side parent order.
    pub groups: Vec<Contribution>,
}

/// One contribution to a split or consolidation, without additional ownership.
#[derive(Debug, Clone, Serialize)]
pub struct Contribution {
    /// Parent on the other side.
    pub parent: EntityId,
    /// Primary pairs that supply this contribution, including header evidence.
    pub matches: Vec<MatchId>,
    /// Number of tentative matches included in the contribution.
    pub tentative: usize,
    /// Whether these children stayed with their corresponding parent.
    pub retained: bool,
}

/// Confidence of a proposed continuation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MatchState {
    /// Explicitly requested by the user.
    ConfirmedByUser,
    /// Sufficiently distinctive and stable evidence.
    Strong,
    /// Accepted for default review, but weaker than strong.
    Tentative,
    /// Competing explanations without a defensible unique choice.
    Ambiguous,
    /// No accepted continuation.
    Unmatched,
}

impl MatchState {
    /// Stable report label.
    pub fn as_str(self) -> &'static str {
        match self {
            MatchState::ConfirmedByUser => "confirmed",
            MatchState::Strong => "strong",
            MatchState::Tentative => "tentative",
            MatchState::Ambiguous => "ambiguous",
            MatchState::Unmatched => "unmatched",
        }
    }
}

/// Feature values that contributed to a primary correspondence.
#[derive(Debug, Clone, Default, Serialize)]
pub struct MatchEvidence {
    /// The unexpanded syntax nodes have identical bytes.
    pub exact_core: bool,
    /// Both declarations and their attachments are identical.
    pub exact_full: bool,
    /// Token overlap in the implementation.
    pub body_similarity: Option<f32>,
    /// Token overlap after removing the declared name.
    pub header_similarity: Option<f32>,
    /// Agreement of the declared names.
    pub name_similarity: Option<f32>,
    /// Overlap in direct child identities.
    pub context_similarity: Option<f32>,
    /// Score advantage over the strongest competing candidate, when computed.
    pub margin: Option<f32>,
    /// Strongest supporting feature.
    pub reason: String,
}

/// A primary continuation relation: one old entity, one new entity.
#[derive(Debug, Clone, Serialize)]
pub struct EntityMatch {
    /// Index of this correspondence.
    pub id: MatchId,
    /// Original declaration.
    pub old: EntityId,
    /// Continuing declaration.
    pub new: EntityId,
    /// Relative similarity under the matching policy.
    pub score: f32,
    /// Confidence assigned after considering competing edges.
    pub state: MatchState,
    /// Observations supporting the pairing.
    pub evidence: MatchEvidence,
}

/// A retrieved candidate left out of the primary assignment.
#[derive(Debug, Clone, Serialize)]
pub struct Alternative {
    /// Original declaration.
    pub old: EntityId,
    /// Potential destination.
    pub new: EntityId,
    /// Relative similarity under the matching policy.
    pub score: f32,
    /// Supporting evidence and local margin.
    pub evidence: MatchEvidence,
}
