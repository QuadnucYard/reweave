//! Review full comment groups and relocation maps.

use super::*;

#[test]
fn relocation_map_groups_items_by_destination_and_source_module() {
    let alpha =
        "pub fn alpha(value: u32) -> u32 {\n    let doubled = value * 2;\n    doubled + 1\n}\n";
    let beta =
        "pub fn beta(value: u32) -> u32 {\n    let squared = value * value;\n    squared + 2\n}\n";
    let gamma =
        "pub fn gamma(value: u32) -> u32 {\n    let shifted = value << 1;\n    shifted + 3\n}\n";
    let merged = format!("{alpha}\n{beta}\n{gamma}");
    let first = format!("{alpha}\n{beta}");
    let diff = run(
        &[("src/a.rs", first.as_str()), ("src/b.rs", gamma)],
        &[("src/merged.rs", merged.as_str())],
    );
    let output = terminal(
        &diff,
        &TerminalOptions {
            relocations: true,
            ..TerminalOptions::default()
        },
    );
    assert!(output.contains("relocations:"), "{output}");
    assert!(output.contains("  src/merged.rs"), "{output}");
    assert!(output.contains("    from src/a.rs (2 items)"), "{output}");
    assert!(output.contains("    from src/b.rs (1 item)"), "{output}");
    assert!(output.contains("callable alpha"), "{output}");
}

#[test]
fn extracted_field_reports_new_owner_and_relocation_source() {
    let old =
        "pub struct Alpha {\n    pub association_applies: Option<bool>,\n    pub first: u32,\n}\n";
    let new_a = "pub struct Alpha {\n    pub first: u32,\n}\n";
    let new_b =
        "pub struct Beta {\n    pub association_applies: Option<bool>,\n    pub extra: u32,\n}\n";
    let diff = run(
        &[("src/a.rs", old)],
        &[("src/a.rs", new_a), ("src/b.rs", new_b)],
    );
    let output = terminal(
        &diff,
        &TerminalOptions {
            relocations: true,
            ..TerminalOptions::default()
        },
    );
    assert!(
        output.contains("member association_applies  [moved, reparented]"),
        "{output}"
    );
    assert!(output.contains("owner: Alpha -> Beta"), "{output}");
    assert!(output.contains("relocations:"), "{output}");
    assert!(output.contains("    from src/a.rs (1 item)"), "{output}");
}

#[test]
fn comment_loss_reports_missing_doc_lines_and_body_comments() {
    let old = "/// First line.\n/// Second line.\nfn sample() {\n    // Body note.\n    let value = 1;\n}\n";
    let new = "/// First line.\nfn sample() {\n    let value = 1;\n}\n";
    let diff = run(&[("src/a.rs", old)], &[("src/a.rs", new)]);
    let output = terminal(
        &diff,
        &TerminalOptions {
            comment_loss: true,
            ..TerminalOptions::default()
        },
    );
    assert!(output.contains("comment diff: -2 +1"), "{output}");
    assert!(
        output.contains("- src/a.rs:1  doc  callable sample  [item continues]"),
        "{output}"
    );
    assert!(output.contains("item: fn sample()"), "{output}");
    assert!(output.contains("| /// First line."), "{output}");
    assert!(output.contains("| /// Second line."), "{output}");
    assert!(
        output.contains("+ src/a.rs:1  doc  callable sample"),
        "{output}"
    );
    assert!(
        output.contains("src/a.rs:4  comment  callable sample"),
        "{output}"
    );
    assert!(output.contains("// Body note."), "{output}");
}

#[test]
fn doc_comment_group_stays_together_across_a_blank_line() {
    let old = "//! First paragraph.\n\n//! Second paragraph.\nfn sample() {}\n";
    let new = "//! First paragraph.\nfn sample() {}\n";
    let diff = run(&[("src/a.rs", old)], &[("src/a.rs", new)]);
    let output = terminal(
        &diff,
        &TerminalOptions {
            comment_loss: true,
            ..TerminalOptions::default()
        },
    );
    assert!(output.contains("comment diff: -1 +1"), "{output}");
    assert_eq!(output.matches("- src/a.rs:1  doc").count(), 1, "{output}");
    assert_eq!(output.matches("+ src/a.rs:1  doc").count(), 1, "{output}");
    assert!(output.contains("| //! First paragraph."), "{output}");
    assert!(output.contains("| //! Second paragraph."), "{output}");
}

#[test]
fn added_comment_is_shown_after_removed_comments() {
    let diff = run(
        &[("src/a.rs", "fn sample() {}\n")],
        &[("src/a.rs", "/// New doc.\nfn sample() {}\n")],
    );
    let output = terminal(
        &diff,
        &TerminalOptions {
            comment_loss: true,
            ..TerminalOptions::default()
        },
    );
    assert!(output.contains("comment diff: -0 +1"), "{output}");
    assert!(
        output.contains("+ src/a.rs:1  doc  callable sample"),
        "{output}"
    );
    assert!(output.contains("| /// New doc."), "{output}");
}

#[test]
fn moved_comment_is_not_reported_lost() {
    let old = "fn first() {\n    // Shared note.\n    let value = 1;\n}\n";
    let new = "fn second() {\n    // Shared note.\n    let value = 1;\n}\n";
    let diff = run(&[("src/a.rs", old)], &[("src/b.rs", new)]);
    let output = terminal(
        &diff,
        &TerminalOptions {
            comment_loss: true,
            ..TerminalOptions::default()
        },
    );
    assert!(output.contains("comment diff: none"), "{output}");
}

#[test]
fn comment_marker_change_does_not_report_content_loss() {
    let old = "/// Shared note.\nfn first() {}\n";
    let new = "//! Shared note.\nfn first() {}\n";
    let diff = run(&[("src/a.rs", old)], &[("src/a.rs", new)]);
    let output = terminal(
        &diff,
        &TerminalOptions {
            comment_loss: true,
            ..TerminalOptions::default()
        },
    );
    assert!(output.contains("comment diff: none"), "{output}");
}

#[test]
fn removed_comment_reports_that_its_item_was_removed_too() {
    let old = "/// Old doc.\nfn removed() {\n    // Old body note.\n}\n";
    let diff = run(&[("src/a.rs", old)], &[]);
    let output = terminal(
        &diff,
        &TerminalOptions {
            comment_loss: true,
            ..TerminalOptions::default()
        },
    );
    assert!(
        output.contains("doc  callable removed  [item deleted]"),
        "{output}"
    );
    assert!(output.contains("item: fn removed()"), "{output}");
    assert!(
        output.contains("comment  callable removed  [item deleted]"),
        "{output}"
    );
}

#[test]
fn p06_duplicate_content_stays_with_its_continuing_owner() {
    let before = "/// Note\nfn first() {}\n/// Note\nfn second() {}\n";
    let after = "fn first() {}\n/// Note\nfn second() {}\n";
    let diff = run(&[("a.rs", before)], &[("a.rs", after)]);
    let text = terminal(
        &diff,
        &TerminalOptions {
            comment_loss: true,
            ..Default::default()
        },
    );
    assert!(
        text.contains("comment diff: -1 +0") && text.contains("- a.rs:1  doc  callable first"),
        "{text}"
    );
}

#[test]
fn f17_same_text_can_change_owner_without_content_loss() {
    let before = "/// Note\nfn first() {}\nfn second() {}\n";
    let after = "fn first() {}\n/// Note\nfn second() {}\n";
    let diff = run(&[("a.rs", before)], &[("a.rs", after)]);
    let text = terminal(
        &diff,
        &TerminalOptions {
            comment_loss: true,
            ..Default::default()
        },
    );
    assert!(
        text.contains("comment diff: none") && text.contains("changed comment attachment"),
        "{text}"
    );
}

#[test]
fn empty_doc_style_block_comment_is_ignored() {
    let diff = run(&[("a.rs", "/**/\nfn f() {}\n")], &[("a.rs", "fn f() {}\n")]);
    let text = terminal(
        &diff,
        &TerminalOptions {
            comment_loss: true,
            ..Default::default()
        },
    );
    assert!(text.contains("comment diff: none"), "{text}");
}
