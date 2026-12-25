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
