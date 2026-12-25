//! Per-language matching and indentation-policy checks.

use super::*;

#[test]
fn javascript_template_string_indentation_is_content() {
    let js = run(
        &[(
            "src/msg.js",
            "export function message(name) {\n  const a = 1;\n  const b = 2;\n  return `hi\n  ${name}\n  ${a + b}`;\n}\n",
        )],
        &[(
            "src/msg.js",
            "export function message(name) {\n  const a = 1;\n  const b = 2;\n  return `hi\n    ${name}\n  ${a + b}`;\n}\n",
        )],
    );
    let msg = match_for(&js, "message");
    let edits: Vec<&SourceEdit> = js
        .comparisons
        .iter()
        .filter(|comparison| comparison.owner == ComparisonOwner::Match(msg.id))
        .flat_map(|comparison| &comparison.edits)
        .collect();
    assert!(
        !edits
            .iter()
            .any(|edit| matches!(edit, SourceEdit::Indentation { .. })),
        "{edits:#?}"
    );
}

#[test]
fn matching_shares_javascript_profile_extensions() {
    let body =
        "export function compute(value) {\n  const next = value * 2;\n  return next + 1;\n}\n";
    let same_profile = run(&[("src/a.js", body)], &[("src/a.mjs", body)]);
    let moved = change(&same_profile, "compute");
    assert!(
        moved.properties.relocated || moved.properties.inherited_relocation,
        "{moved:#?}"
    );
}

#[test]
fn typescript_accessibility_change_preserves_identity() {
    let ts = run(
        &[(
            "src/client.ts",
            "class Client {\n  private fetchData(id: string): string {\n    return id.trim();\n  }\n}\n",
        )],
        &[(
            "src/client.ts",
            "class Client {\n  public fetchData(id: string): string {\n    return id.trim();\n  }\n}\n",
        )],
    );
    let entry = match_for(&ts, "fetchData");
    assert_eq!(entry.state, MatchState::Strong);
}

#[test]
fn matching_separates_javascript_and_typescript_profiles() {
    let body =
        "export function compute(value) {\n  const next = value * 2;\n  return next + 1;\n}\n";
    let different_profile = run(&[("src/a.js", body)], &[("src/a.ts", body)]);
    assert!(
        different_profile.matches.is_empty(),
        "{different_profile:#?}"
    );
}

#[test]
fn python_decorator_and_multiline_string_preserve_identity_and_content() {
    let diff = run(
        &[(
            "src/old.py",
            "def render(name: str) -> str:\n    body = \"\"\"\n    line one\n    line two\n    \"\"\"\n    return name + body\n",
        )],
        &[(
            "src/new.py",
            "@lru_cache\ndef render(name: str) -> str:\n    body = \"\"\"\n        line one\n    line two\n    \"\"\"\n    return name + body\n",
        )],
    );
    let entry = match_for(&diff, "render");
    let change = change(&diff, "render");
    assert!(
        change.properties.relocated || change.properties.inherited_relocation,
        "{change:#?}"
    );
    let edits: Vec<&SourceEdit> = diff
        .comparisons
        .iter()
        .filter(|comparison| comparison.owner == ComparisonOwner::Match(entry.id))
        .flat_map(|comparison| &comparison.edits)
        .collect();
    assert!(
        !edits
            .iter()
            .any(|edit| matches!(edit, SourceEdit::Indentation { .. })),
        "{edits:#?}"
    );
}

#[test]
fn python_suite_reindent_is_content_not_cosmetic_indentation() {
    let before = "def check(flag, items):\n    for item in items:\n        if flag:\n            return item\n    return None\n";
    let after = "def check(flag, items):\n    for item in items:\n        if flag:\n            pass\n        return item\n    return None\n";
    let diff = run(&[("src/check.py", before)], &[("src/check.py", after)]);
    let entry = match_for(&diff, "check");
    let edits: Vec<&SourceEdit> = diff
        .comparisons
        .iter()
        .filter(|comparison| comparison.owner == ComparisonOwner::Match(entry.id))
        .flat_map(|comparison| &comparison.edits)
        .collect();
    assert!(
        !edits
            .iter()
            .any(|edit| matches!(edit, SourceEdit::Indentation { .. })),
        "{edits:#?}"
    );
    assert!(
        edits
            .iter()
            .any(|edit| matches!(edit, SourceEdit::Delete { .. } | SourceEdit::Insert { .. })),
        "{edits:#?}"
    );
}

#[test]
fn typst_cross_file_move_tracks_function_definition() {
    let diff = run(
        &[(
            "a.typ",
            "#let badge(text) = box(inset: 4pt, fill: aqua, text)\n#let title = [Doc]\n",
        )],
        &[
            ("a.typ", "#let title = [Doc]\n"),
            (
                "b.typ",
                "#let badge(text) = box(inset: 4pt, fill: aqua, text)\n",
            ),
        ],
    );
    let change = change(&diff, "badge");
    assert!(
        change.properties.relocated || change.properties.inherited_relocation,
        "{change:#?}"
    );
    assert!(!change.properties.modified, "{change:#?}");
}
