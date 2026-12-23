//! Source comparison, change transport and verification.

mod features;
mod matching;

pub use matching::{Correspondence, MatchOptions, correspond};
use reweave_model::{Snapshot, SourceForest};
use reweave_parse::{ExtractionCache, ProfileError, ProfileSet, extract_cached};

/// A run shares trusted syntax profiles and parsed content across its inputs.
pub struct Engine {
    profiles: ProfileSet,
    cache: ExtractionCache,
}

impl Engine {
    /// Validate the bundled profiles before examining source files.
    pub fn new() -> Result<Self, ProfileError> {
        Ok(Self {
            profiles: ProfileSet::builtin()?,
            cache: Default::default(),
        })
    }

    /// Grammar releases and profile fingerprints for reproducible reports.
    pub fn profile_id(&self) -> String {
        self.profiles
            .languages()
            .map(|p| format!("{} {}", p.grammar_version, p.fingerprint()))
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// Extract all declarations, including those in unchanged files.
    pub fn inspect(&mut self, tree: &Snapshot) -> SourceForest {
        extract_cached(tree.files().to_vec(), &self.profiles, &mut self.cache)
    }
}
