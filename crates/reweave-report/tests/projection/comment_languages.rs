//! Per-language comment classification, merging, and matching checks.

use super::*;

fn comment_diff(old: &[(&str, &str)], new: &[(&str, &str)]) -> String {
    let diff = run(old, new);
    terminal(
        &diff,
        &TerminalOptions {
            comment_loss: true,
            ..Default::default()
        },
    )
}

#[test]
fn javascript_bang_block_comment_is_not_an_inner_doc_comment() {
    let before = "/*! License banner. */\nexport function run() {}\n";
    let after = "export function run() {}\n";
    let text = comment_diff(&[("src/index.js", before)], &[("src/index.js", after)]);
    assert!(text.contains("comment diff: -1 +0"), "{text}");
    assert!(!text.contains("  doc"), "{text}");
    assert!(text.contains("  comment"), "{text}");
}

#[test]
fn javascript_html_comment_strips_delimiters() {
    let before = "<!-- legacy note -->\nexport function run() {}\n";
    let after = "// legacy note\nexport function run() {}\n";
    let text = comment_diff(&[("src/index.js", before)], &[("src/index.js", after)]);
    assert!(text.contains("comment diff: none"), "{text}");
}

#[test]
fn typescript_triple_slash_directives_are_ordinary_comments() {
    let before = "/// <reference types=\"node\" />\n\n/// <reference path=\"./env.d.ts\" />\nexport const value = 1;\n";
    let text = comment_diff(&[("src/env.ts", before)], &[]);
    assert!(text.contains("comment diff: -2 +0"), "{text}");
    assert!(!text.contains("  doc  "), "{text}");
    assert!(text.contains("  comment"), "{text}");
}
