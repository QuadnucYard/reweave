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
