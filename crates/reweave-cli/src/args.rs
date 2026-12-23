//! Command line review and capture policies.

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};
use glob::Pattern;

use crate::providers::directory::Capture;

#[derive(Parser)]
#[command(
    name = "reweave",
    version,
    about = "Review source changes across refactors"
)]
pub(crate) struct Cli {
    #[command(subcommand)]
    pub(crate) command: Command,
}

#[derive(Subcommand)]
pub(crate) enum Command {
    /// Compare two source trees across paths and declaration boundaries.
    Diff(DiffArgs),
    /// Show extracted entities, ownership and parser diagnostics.
    Inspect {
        /// File or directory to inspect.
        path: PathBuf,
        /// Emit a machine-readable description.
        #[arg(long)]
        json: bool,
        #[command(flatten)]
        capture: Capture,
    },
}

#[derive(Args)]
pub(crate) struct DiffArgs {
    /// Original file, directory or revision.
    #[arg(short = 'f', long, requires = "to", required_unless_present = "rev")]
    pub(crate) from: Option<PathBuf>,
    /// Compared file, directory or revision.
    #[arg(short = 't', long, requires = "from", required_unless_present = "rev")]
    pub(crate) to: Option<PathBuf>,
    /// Compare a revision to its sole parent or the empty tree.
    #[arg(short='r', long, visible_alias="ref", conflicts_with_all=["from","to"])]
    pub(crate) rev: Option<String>,
    /// Select the repository for revision lookups.
    #[arg(short = 'R', long, visible_alias = "repo")]
    pub(crate) repository: Option<PathBuf>,
    #[command(flatten)]
    pub(crate) capture: Capture,
    /// Display declarations touching either endpoint of a path glob.
    #[arg(long, value_name = "PATTERN")]
    pub(crate) path: Vec<Pattern>,
    /// Output a terminal review or canonical JSON.
    #[arg(long, value_enum, default_value_t = Format::Terminal)]
    pub(crate) format: Format,
    /// Embed all original text and binary payloads in JSON.
    #[arg(long)]
    pub(crate) self_contained: bool,
    /// Indent JSON output.
    #[arg(long)]
    pub(crate) pretty: bool,
    /// Show declarations, item hunks or raw file changes.
    #[arg(long, value_enum, default_value_t = ViewArg::Entity)]
    pub(crate) view: ViewArg,
    /// Exclude tentative continuations.
    #[arg(long)]
    pub(crate) strict: bool,
    /// Hide content-unchanged relocations.
    #[arg(long)]
    pub(crate) exclude_pure_moves: bool,
    /// Include support and competing candidates.
    #[arg(long)]
    pub(crate) explain_matches: bool,
    /// Summarize destinations and original source modules.
    #[arg(long, visible_alias = "relocation-map")]
    pub(crate) relocations: bool,
    /// Review all removed and added comment groups.
    #[arg(long, visible_aliases = ["lost-comments", "comment-diff"])]
    pub(crate) comment_loss: bool,
    /// Count structural changes and touched lines.
    #[arg(long)]
    pub(crate) stat: bool,
    /// Skip coverage checks for diagnostic review.
    #[arg(long, conflicts_with = "exit_code")]
    pub(crate) no_verify: bool,
    /// Return 1 on a difference and 2 on error.
    #[arg(long)]
    pub(crate) exit_code: bool,
    /// Color terminal output.
    #[arg(long, value_enum, default_value_t = When::Auto)]
    pub(crate) color: When,
    /// Page terminal output through $REWEAVE_PAGER or $PAGER.
    #[arg(long, value_enum, default_value_t = When::Auto)]
    pub(crate) pager: When,
}

#[derive(Clone, Copy, ValueEnum)]
pub(crate) enum When {
    Auto,
    Always,
    Never,
}

#[derive(Clone, Copy, ValueEnum)]
pub(crate) enum ViewArg {
    Entity,
    Hunks,
    Files,
}

#[derive(Clone, Copy, ValueEnum, PartialEq, Eq)]
pub(crate) enum Format {
    Terminal,
    Json,
}
