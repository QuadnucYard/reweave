//! Verify terminal projections through the public comparison API.

#[path = "projection/comment_languages.rs"]
mod comment_languages;
#[path = "projection/comments.rs"]
mod comments;
#[path = "projection/entities.rs"]
mod entities;
#[path = "projection/files.rs"]
mod files;
#[path = "projection/formatting_languages.rs"]
mod formatting_languages;
#[path = "projection/hunks.rs"]
mod hunks;

use reweave_engine::{MatchOptions, diff};
use reweave_model::{RepoPath, RepositoryDiff, SourceFile, SourceForest};
use reweave_parse::{ProfileSet, extract};
use reweave_report::{TerminalOptions, View, terminal};

fn forest(files: &[(&str, &str)]) -> SourceForest {
    let files = files
        .iter()
        .map(|(path, text)| {
            SourceFile::new(RepoPath::new(*path).unwrap(), text.as_bytes().to_vec())
        })
        .collect();
    extract(files, &ProfileSet::builtin().unwrap())
}

fn run(old: &[(&str, &str)], new: &[(&str, &str)]) -> RepositoryDiff {
    diff(forest(old), forest(new), &MatchOptions::default())
        .unwrap()
        .into_inner()
}
