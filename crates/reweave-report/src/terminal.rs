//! Terminal projections: entity-oriented review and raw file fallback.

mod comments;
mod entities;
mod evidence;
mod files;
mod hunks;
mod imports;
mod lines;
mod locations;
mod relocations;
mod residual;
mod sections;
mod statistics;

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
};

use glob::Pattern;
use hunks::render_comparison;
use imports::{change_is_import, import_section_path, render_import_section};
use lines::display_lines;
use locations::{write_change_header, write_locations};
use residual::render_residual;
use reweave_model::{
    ByteRange, ComparisonOwner, Diagnostic, EntityCategory, EntityChange, FileId, MatchState,
    RepositoryDiff, Severity, SourceComparison, SourceEdit, SourceForest,
};
use sections::*;
use statistics::write_entity_stats;

use crate::{
    style::{self, colored},
    util::{change_title, file_line_starts, line_number, property_labels, span_lines},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Organization of terminal review material.
pub enum View {
    /// Globally aligned entity changes (default).
    Entity,
    /// Entity changes with unified `@@` hunk headers and per-hunk file names.
    Hunks,
    /// Complete file contents under the recorded root pairing.
    Files,
}

/// Presentation policy. All filters operate on the finished comparison.
pub struct TerminalOptions {
    /// Review by declaration or local hunk.
    pub view: View,
    /// Unchanged lines around each edit.
    pub context: usize,
    /// Show evidence and competing assignments.
    pub explain: bool,
    /// Include whole-comparison totals.
    pub stats: bool,
    /// Group moved declarations by destination and source.
    pub relocations: bool,
    /// Compare normalized comment occurrences independently of exact edits.
    pub comment_loss: bool,
    /// Enable ANSI styles.
    pub color: bool,
    /// Repository path globs matched against either endpoint.
    pub paths: Vec<Pattern>,
    /// Hide matched items whose content is unchanged and whose only change is
    /// relocation.
    pub exclude_pure_moves: bool,
}

impl TerminalOptions {
    fn visible(&self, old: Option<&str>, new: Option<&str>) -> bool {
        self.paths.is_empty()
            || old
                .into_iter()
                .chain(new)
                .any(|p| self.paths.iter().any(|glob| glob.matches(p)))
    }
}

impl Default for TerminalOptions {
    fn default() -> Self {
        Self {
            view: View::Entity,
            context: 3,
            explain: false,
            stats: false,
            relocations: false,
            comment_loss: false,
            color: false,
            exclude_pure_moves: false,
            paths: Vec::new(),
        }
    }
}

/// Render a complete terminal review with no environment or subprocess access.
pub fn terminal(diff: &RepositoryDiff, options: &TerminalOptions) -> String {
    let mut out = String::new();
    let caches = Caches::build(diff);
    write_summary(&mut out, diff, options);
    if options.comment_loss {
        comments::write_comment_losses(&mut out, diff, options);
    }
    files::write_entries(&mut out, diff, &caches, options);
    if options.view != View::Files {
        entities::write_entities(&mut out, diff, &caches, options);
    }
    evidence::write_evidence(&mut out, diff, options);
    if options.stats && options.view != View::Files {
        write_entity_stats(&mut out, diff, &caches, options.color);
    }
    if options.relocations {
        relocations::write_relocation_map(&mut out, diff, options);
    }
    out
}

struct Display {
    prefix: char,
    old_number: Option<u64>,
    new_number: Option<u64>,
    old_count: u64,
    new_count: u64,
    text: String,
    changed: bool,
}

struct Caches {
    old: Vec<Vec<u64>>,
    new: Vec<Vec<u64>>,
}

impl Caches {
    fn build(diff: &RepositoryDiff) -> Self {
        let old = (0..diff.old.files().len())
            .map(|index| file_line_starts(&diff.old, FileId(index as u32)))
            .collect();
        let new = (0..diff.new.files().len())
            .map(|index| file_line_starts(&diff.new, FileId(index as u32)))
            .collect();
        Self { old, new }
    }
}

fn write_summary(out: &mut String, diff: &RepositoryDiff, options: &TerminalOptions) {
    let filtered_moves = if options.exclude_pure_moves {
        diff.changes
            .iter()
            .filter(|change| change.is_pure_move())
            .count()
    } else {
        0
    };

    let added = diff
        .changes
        .iter()
        .filter(|change| change.properties.added)
        .count();
    let deleted = diff
        .changes
        .iter()
        .filter(|change| change.properties.deleted)
        .count();
    let _ = writeln!(
        out,
        "reweave: {} matches, {added} added, {deleted} deleted, {} entities",
        diff.matches.len(),
        diff.old.entity_count() - diff.old.files().len()
    );
    if diff.coverage.complete {
        let _ = writeln!(
            out,
            "coverage: {}",
            colored(style::added(), "complete", options.color)
        );
        if filtered_moves > 0 {
            let _ = writeln!(
                out,
                "filtered: {}",
                colored(
                    style::dim(),
                    format!(
                        "{filtered_moves} content-unchanged move{}",
                        if filtered_moves == 1 { "" } else { "s" }
                    ),
                    options.color
                )
            );
        }
    } else {
        let _ = writeln!(
            out,
            "coverage: {}",
            colored(
                style::error(),
                format!("INCOMPLETE ({} errors)", diff.coverage.errors.len()),
                options.color
            )
        );
    }
}
