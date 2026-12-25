//! Source comparison, change transport and verification.

mod features;
mod local;
mod matching;
mod structural;
mod verify;

use std::{fmt, ops::Deref};

pub use matching::{Correspondence, MatchOptions, correspond};
use reweave_model::{CoverageReport, Diagnostic, RepositoryDiff, Side, Snapshot, SourceForest};
use reweave_parse::{ExtractionCache, ProfileError, ProfileSet, extract_cached};
pub use verify::verify_diff;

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

    /// Registered language names in deterministic order.
    pub fn languages(&self) -> Vec<&str> {
        self.profiles
            .languages()
            .map(|p| p.language.as_str())
            .collect()
    }

    /// Registered grammar versions in deterministic order.
    pub fn grammars(&self) -> Vec<&str> {
        self.profiles
            .languages()
            .map(|p| p.grammar_version.as_str())
            .collect()
    }

    /// Extract all declarations, including those in unchanged files.
    pub fn inspect(&mut self, tree: &Snapshot) -> SourceForest {
        extract_cached(tree.files().to_vec(), &self.profiles, &mut self.cache)
    }
}

/// Successful review with checked layouts and complete edit coverage.
#[derive(Debug)]
pub struct VerifiedDiff(RepositoryDiff);

impl Deref for VerifiedDiff {
    type Target = RepositoryDiff;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl VerifiedDiff {
    /// Discard the verification guarantee and take the underlying records.
    pub fn into_inner(self) -> RepositoryDiff {
        self.0
    }
}

/// A comparison failed the canonical integrity checks.
#[derive(Debug)]
pub struct VerificationError(pub Vec<String>);

impl fmt::Display for VerificationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "verification failed: {}", self.0.join(", "))
    }
}
impl std::error::Error for VerificationError {}

impl Engine {
    /// Compare complete inputs, sharing extraction work across both sides.
    pub fn compare(
        &mut self,
        old: &Snapshot,
        new: &Snapshot,
        options: &MatchOptions,
    ) -> Result<VerifiedDiff, VerificationError> {
        diff(self.inspect(old), self.inspect(new), options)
    }

    /// Diagnostic review without a verification guarantee.
    pub fn compare_unverified(
        &mut self,
        old: &Snapshot,
        new: &Snapshot,
        options: &MatchOptions,
    ) -> RepositoryDiff {
        analyze(self.inspect(old), self.inspect(new), options)
    }
}

/// Compare two extracted source forests and verify the resulting edit stream.
pub fn diff(
    old: SourceForest,
    new: SourceForest,
    options: &MatchOptions,
) -> Result<VerifiedDiff, VerificationError> {
    let mut result = analyze(old, new, options);
    result.coverage = verify_diff(&result);
    if !result.coverage.complete {
        return Err(VerificationError(result.coverage.errors));
    }
    Ok(VerifiedDiff(result))
}

fn analyze(old: SourceForest, new: SourceForest, options: &MatchOptions) -> RepositoryDiff {
    let matching = correspond(&old, &new, options);
    let local = local::compare(&old, &new, &matching.matches, &matching.root_matches);
    let structural = structural::analyze(
        &old,
        &new,
        &matching.matches,
        &matching.root_matches,
        &local.modified,
    );

    let mut diagnostics: Vec<Diagnostic> = Vec::new();
    diagnostics.extend(old.diagnostics().iter().cloned().map(|d| d.on(Side::Old)));
    diagnostics.extend(new.diagnostics().iter().cloned().map(|d| d.on(Side::New)));
    diagnostics.extend(matching.diagnostics);
    diagnostics.extend(local.diagnostics);
    diagnostics.extend(structural.diagnostics);
    for (old_file, new_file) in &matching.root_matches {
        let old_path = old.file(*old_file).path.as_str();
        let new_path = new.file(*new_file).path.as_str();
        if old_path != new_path {
            diagnostics.push(
                Diagnostic::info(
                    format!("file `{old_path}` continues as `{new_path}`"),
                    Some(*old_file),
                    None,
                )
                .on(Side::Old),
            );
        }
    }

    RepositoryDiff {
        old,
        new,
        matches: matching.matches,
        alternatives: matching.alternatives,
        changes: structural.changes,
        splits: structural.splits,
        consolidations: structural.consolidations,
        comparisons: local.comparisons,
        root_matches: matching.root_matches,
        diagnostics,
        coverage: CoverageReport {
            complete: false,
            errors: vec!["unchecked (--no-verify)".into()],
        },
    }
}
