//! Raw file context and byte fidelity.

use super::*;

#[test]
fn files_view_emits_unified_hunks() {
    let diff = run(
        &[("src/a.rs", "fn parse() -> Expr {\n    Expr::Unit\n}\n")],
        &[("src/a.rs", "fn parse() -> Expr {\n    Expr::Call()\n}\n")],
    );
    let options = TerminalOptions {
        view: View::Files,
        context: 2,
        explain: false,
        stats: true,
        color: false,
        exclude_pure_moves: false,
        ..Default::default()
    };
    let output = terminal(&diff, &options);
    assert!(output.contains("@@ -"), "{output}");
    assert!(output.contains("-    Expr::Unit"), "{output}");
    assert!(output.contains("+    Expr::Call()"), "{output}");
    assert!(output.contains("statistics (raw files)"), "{output}");
}

#[test]
fn files_view_collapses_indentation_only_changes() {
    let diff = run(
        &[("src/a.rs", "fn f() {\n    let x = 1;\n    x + 1\n}\n")],
        &[(
            "src/a.rs",
            "fn f() {\n        let x = 1;\n        x + 1\n}\n",
        )],
    );
    let output = terminal(
        &diff,
        &TerminalOptions {
            view: View::Files,
            stats: true,
            ..TerminalOptions::default()
        },
    );
    assert!(output.contains("~        let x = 1;"), "{output}");
    assert!(output.contains(" fn f() {"), "{output}");
    assert!(output.contains(" }"), "{output}");
    assert!(output.contains("indentation-only lines"), "{output}");
}

#[test]
fn p05_raw_view_preserves_multiline_string_changes() {
    let diff = run(
        &[("a.rs", "fn f() { let x = \"a\n b\"; }")],
        &[("a.rs", "fn f() { let x = \"a\n  b\"; }")],
    );
    let output = terminal(
        &diff,
        &TerminalOptions {
            view: View::Files,
            ..Default::default()
        },
    );
    assert!(
        output.contains("- b\"") && output.contains("+  b\""),
        "{output}"
    );
}

#[test]
fn one_sided_files_have_headers_and_exact_totals() {
    let diff = run(&[], &[("a.txt", "hello\n")]);
    let text = terminal(
        &diff,
        &TerminalOptions {
            view: View::Files,
            stats: true,
            ..Default::default()
        },
    );
    for phrase in [
        "--- /dev/null",
        "+++ a.txt",
        "@@ -0,0 +1,1 @@ added",
        "+6 -0 bytes",
    ] {
        assert!(text.contains(phrase), "{text}");
    }
}

#[test]
fn p05_reindent_next_to_replacement_stays_distinct() {
    let diff = run(
        &[("a.rs", "fn f() {\n    a();\n    b();\n    c();\n}\n")],
        &[("a.rs", "fn f() {\n    z();\n  b();\n    c();\n}\n")],
    );
    let output = terminal(
        &diff,
        &TerminalOptions {
            view: View::Files,
            ..Default::default()
        },
    );
    assert!(
        output.contains("~  b();") && output.contains("+    z();"),
        "{output}"
    );
}

#[test]
fn files_view_respects_intraline_ignored_tokens() {
    let diff = run(
        &[("a.rs", "use x::{Type, TypeView};\n")],
        &[("a.rs", "use x::TypeView;\n")],
    );
    let output = terminal(
        &diff,
        &TerminalOptions {
            view: View::Files,
            color: true,
            ..Default::default()
        },
    );
    assert!(
        output.contains("use x::{\x1b[4m\x1b[31mType, \x1b[0mTypeView};"),
        "{output:?}"
    );
}

#[test]
fn macro_input_whitespace_is_content_in_every_view() {
    for (before, after) in [
        (
            "fn f() { code!(\n value\n); }\n",
            "fn f() { code!(\n  value\n); }\n",
        ),
        (
            "macro_rules! m { () => {\n value\n} }\n",
            "macro_rules! m { () => {\n  value\n} }\n",
        ),
    ] {
        let diff = run(&[("a.rs", before)], &[("a.rs", after)]);
        for view in [View::Files, View::Entity, View::Hunks] {
            let text = terminal(
                &diff,
                &TerminalOptions {
                    view,
                    ..Default::default()
                },
            );
            assert!(
                text.contains("- value") && text.contains("+  value"),
                "{text}"
            );
        }
    }
}
