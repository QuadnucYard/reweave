//! Terminal and machine-readable views of comparison results.

pub mod inspect;
mod intraline;
mod json;
mod style;
mod terminal;
mod util;

pub use json::{JsonOptions, write_json};
pub use terminal::{TerminalOptions, View, terminal};
