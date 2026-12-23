//! ANSI styling shared by terminal projections. Styling is opt-in and never
//! affects the canonical diff.

use std::fmt::{self, Display};

use anstyle::{AnsiColor, Style};

pub(crate) fn added() -> Style {
    Style::new().fg_color(Some(AnsiColor::Green.into()))
}

pub(crate) fn deleted() -> Style {
    Style::new().fg_color(Some(AnsiColor::Red.into()))
}

pub(crate) fn changed() -> Style {
    Style::new().fg_color(Some(AnsiColor::Cyan.into()))
}

pub(crate) fn label() -> Style {
    Style::new().fg_color(Some(AnsiColor::Yellow.into()))
}

pub(crate) fn dim() -> Style {
    Style::new().dimmed()
}

pub(crate) fn added_segment() -> Style {
    added().underline()
}

pub(crate) fn deleted_segment() -> Style {
    deleted().underline()
}

pub(crate) fn added_hunk() -> Style {
    added().bold().underline()
}

pub(crate) fn deleted_hunk() -> Style {
    deleted().bold().underline()
}

pub(crate) fn modified_hunk() -> Style {
    label().bold().underline()
}

pub(crate) fn bold() -> Style {
    Style::new().bold()
}

pub(crate) fn warning() -> Style {
    Style::new().fg_color(Some(AnsiColor::Yellow.into()))
}

pub(crate) fn error() -> Style {
    Style::new().fg_color(Some(AnsiColor::Red.into())).bold()
}

/// Writes a value wrapped in a style when coloring is enabled.
pub(crate) struct Colored<D> {
    style: Style,
    text: D,
    enabled: bool,
}

pub(crate) fn colored<D: Display>(style: Style, text: D, enabled: bool) -> Colored<D> {
    Colored {
        style,
        text,
        enabled,
    }
}

impl<D: Display> Display for Colored<D> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.enabled {
            write!(formatter, "{}", self.style.render())?;
            Display::fmt(&self.text, formatter)?;
            write!(formatter, "{}", self.style.render_reset())
        } else {
            Display::fmt(&self.text, formatter)
        }
    }
}

pub(crate) fn start(out: &mut String, style: Style, enabled: bool) {
    if enabled {
        use std::fmt::Write;
        let _ = write!(out, "{}", style.render());
    }
}

pub(crate) fn end(out: &mut String, style: Style, enabled: bool) {
    if enabled {
        use std::fmt::Write;
        let _ = write!(out, "{}", style.render_reset());
    }
}
