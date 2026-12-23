//! Terminal and machine-readable views of comparison results.

pub mod inspect;
mod intraline;
mod style;
mod terminal;
mod util;

pub use terminal::{TerminalOptions, View, terminal};
