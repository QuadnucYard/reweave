//! Check hunks in terminal output.

use super::*;

#[test]
fn colored_entity_view_emits_ansi() {
    let diff = run(
        &[("src/a.rs", "fn f() { 1 }\n")],
        &[("src/b.rs", "fn f() { 2 }\n")],
    );
    let colored = terminal(
        &diff,
        &TerminalOptions {
            color: true,
            ..TerminalOptions::default()
        },
    );
    assert!(colored.contains('\x1b'), "{colored}");
    let plain = terminal(
        &diff,
        &TerminalOptions {
            color: false,
            ..TerminalOptions::default()
        },
    );
    assert!(!plain.contains('\x1b'), "{plain}");
}

#[test]
fn entity_view_collapses_indentation_only_changes() {
    let diff = run(
        &[(
            "src/a.rs",
            "fn compute() -> u64 {\n    let value = 1;\n    value + 2\n}\n",
        )],
        &[(
            "src/a.rs",
            "fn compute() -> u64 {\n        let value = 1;\n        value + 2\n}\n",
        )],
    );
    let output = terminal(&diff, &TerminalOptions::default());
    assert!(output.contains("~        let value = 1;"), "{output}");
    assert!(output.contains("~        value + 2"), "{output}");
    assert!(output.contains("      1  {"), "{output}");
    assert!(output.contains("      4  }"), "{output}");
    assert!(!output.contains("indentation changed"), "{output}");
    let stats = terminal(
        &diff,
        &TerminalOptions {
            stats: true,
            ..TerminalOptions::default()
        },
    );
    assert!(stats.contains("indentation-only lines"), "{stats}");
}

#[test]
fn hunks_view_emits_unified_headers_and_moved_paths() {
    let diff = run(
        &[("src/a.rs", "fn moved() {\n    one();\n}\n")],
        &[("src/b.rs", "fn moved() {\n    two();\n}\n")],
    );
    let output = terminal(
        &diff,
        &TerminalOptions {
            view: View::Hunks,
            ..TerminalOptions::default()
        },
    );
    assert!(output.contains("--- src/a.rs"), "{output}");
    assert!(output.contains("+++ src/b.rs"), "{output}");
    assert!(output.contains("@@ -1,3 +1,3 @@"), "{output}");
    assert!(output.contains("-    one();"), "{output}");
    assert!(output.contains("+    two();"), "{output}");
}

#[test]
fn hunks_view_keeps_paths_for_one_sided_entities() {
    let diff = run(
        &[("src/a.rs", "fn keep() {}\n")],
        &[("src/a.rs", "fn keep() {}\nfn added() {}\n")],
    );
    let output = terminal(
        &diff,
        &TerminalOptions {
            view: View::Hunks,
            ..TerminalOptions::default()
        },
    );
    assert!(output.contains("--- src/a.rs"), "{output}");
    assert!(output.contains("+++ src/a.rs"), "{output}");
    assert!(output.contains("@@ -1,0 +2,1 @@"), "{output}");
    assert!(!output.contains("/dev/null"), "{output}");
}

#[test]
fn colored_hunks_distinguish_changed_and_unchanged_regions() {
    let mut old = String::from("fn f() {\n");
    for index in 0..12 {
        old.push_str(&format!("    s{index}();\n"));
    }
    old.push_str("}\n");
    let new = old
        .replace("    s1();", "    changed1();")
        .replace("    s11();", "    changed11();");
    let diff = run(&[("src/a.rs", &old)], &[("src/a.rs", &new)]);
    let output = terminal(
        &diff,
        &TerminalOptions {
            view: View::Hunks,
            color: true,
            ..TerminalOptions::default()
        },
    );
    assert!(output.contains("@@ -"), "{output}");
    assert!(output.contains("modified"), "{output}");
    assert!(output.contains("unchanged lines"), "{output}");
    assert!(output.contains("\u{1b}[4m"), "missing underline: {output}");
    assert!(
        output.contains("\u{1b}[31m"),
        "missing deleted color: {output}"
    );
    assert!(
        output.contains("\u{1b}[32m"),
        "missing added color: {output}"
    );
    assert!(
        !output.contains("\u{1b}[41m"),
        "unexpected background: {output}"
    );
    assert!(
        !output.contains("\u{1b}[42m"),
        "unexpected background: {output}"
    );
}

#[test]
fn intraline_highlight_marks_only_inserted_text() {
    let diff = run(
        &[("src/a.rs", "fn f() {\n    g(1);\n}\n")],
        &[("src/a.rs", "fn f() {\n    g(1, 2);\n}\n")],
    );
    for view in [View::Hunks, View::Files] {
        let output = terminal(
            &diff,
            &TerminalOptions {
                view,
                color: true,
                ..TerminalOptions::default()
            },
        );
        assert!(
            output.contains("\u{1b}[4m\u{1b}[32m, 2\u{1b}[0m"),
            "{view:?}: {output}"
        );
        assert!(
            !output.contains("\u{1b}[32m+    g(1, 2);"),
            "{view:?} colored the whole added line: {output}"
        );
        assert!(
            !output.contains("\u{1b}[42m"),
            "unexpected background: {output}"
        );
    }
}

#[test]
fn whole_file_reindent_shows_marked_indentation_lines() {
    let old = "use std::fmt;\n\nfn alpha() {\n    let x = 1;\n    if x > 0 {\n        println!(\"positive\");\n    }\n}\n";
    let new = old
        .lines()
        .map(|line| {
            if line.is_empty() {
                String::new()
            } else {
                format!("    {line}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    let diff = run(&[("src/a.rs", old)], &[("src/a.rs", &new)]);
    let output = terminal(&diff, &TerminalOptions::default());
    assert!(output.contains("~    fn alpha() "), "{output}");
    assert!(output.contains("~        let x = 1;"), "{output}");
    assert!(!output.contains("residual source"), "{output}");
    assert!(!output.contains("indentation changed"), "{output}");
}

#[test]
fn mixed_reindent_and_content_change_does_not_replace_the_whole_block() {
    let old = "impl Counter {\n    fn increment(&self) -> Option<u32> {\n        // Ignore blocked counters.\n        if self.flags.blocked[self.current] {\n            return None;\n        }\n\n        Some(self.current)\n    }\n}\n";
    let new = "fn increment(context: &Context, current: u32) -> Option<u32> {\n    // Ignore blocked counters.\n    if context.flags.blocked[current] {\n        return None;\n    }\n    Some(current)\n}\n";
    let diff = run(&[("src/a.rs", old)], &[("src/a.rs", new)]);
    let output = terminal(&diff, &TerminalOptions::default());
    assert!(
        output.contains("~    // Ignore blocked counters."),
        "{output}"
    );
    assert!(output.contains("if self.flags.blocked"), "{output}");
    assert!(output.contains("if context.flags.blocked"), "{output}");
    assert!(output.contains("~        return None;"), "{output}");
    assert!(output.contains("-impl Counter {"), "{output}");
    assert!(
        output.contains("[child declarations shown separately]"),
        "{output}"
    );
}
