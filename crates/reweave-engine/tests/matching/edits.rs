//! Review edits across snapshots.

use super::*;

#[test]
fn indentation_only_change_is_compact_and_lossless() {
    let diff = run(
        &[(
            "src/a.rs",
            "fn compute() -> u64 {\n    let value = 1;\n    let label = \"ok\";\n    value + 2\n}\n",
        )],
        &[(
            "src/a.rs",
            "fn compute() -> u64 {\n        let value = 1;\n        let label = \"ok\";\n        value + 2\n}\n",
        )],
    );
    let entry = match_for(&diff, "compute");
    let change = change(&diff, "compute");
    assert!(change.properties.modified);
    let indentation = diff
        .comparisons
        .iter()
        .filter(|comparison| comparison.owner == ComparisonOwner::Match(entry.id))
        .flat_map(|comparison| &comparison.edits)
        .filter(|edit| matches!(edit, SourceEdit::Indentation { .. }))
        .count();
    assert_eq!(indentation, 1, "{:#?}", diff.comparisons);
    assert!(edits_text(&diff, entry.id).is_empty());
}

#[test]
fn moved_and_reindented_entity_still_continues() {
    let diff = run(
        &[(
            "src/old.rs",
            "fn compute() -> u64 {\n    let value = 1;\n    value + 2\n}\n",
        )],
        &[(
            "src/new.rs",
            "fn compute() -> u64 {\n        let value = 1;\n        value + 2\n}\n",
        )],
    );
    let entry = match_for(&diff, "compute");
    let change = change(&diff, "compute");
    assert!(
        change.properties.relocated || change.properties.inherited_relocation,
        "{change:#?}"
    );
    assert!(matches!(
        entry.state,
        MatchState::Strong | MatchState::Tentative
    ));
    assert!(diff.comparisons.iter().any(|comparison| {
        comparison.owner == ComparisonOwner::Match(entry.id)
            && comparison
                .edits
                .iter()
                .any(|edit| matches!(edit, SourceEdit::Indentation { .. }))
    }));
}

#[test]
fn indentation_inside_a_multiline_string_is_content() {
    let diff = run(
        &[(
            "src/a.rs",
            "fn text() -> &'static str {\n    let first = 1;\n    let second = 2;\n    let value = \"a\n    b\";\n    let total = first + second;\n    let _ = total;\n    value\n}\n",
        )],
        &[(
            "src/a.rs",
            "fn text() -> &'static str {\n    let first = 1;\n    let second = 2;\n    let value = \"a\n        b\";\n    let total = first + second;\n    let _ = total;\n    value\n}\n",
        )],
    );
    let entry = match_for(&diff, "text");
    let edits: Vec<&SourceEdit> = diff
        .comparisons
        .iter()
        .filter(|comparison| comparison.owner == ComparisonOwner::Match(entry.id))
        .flat_map(|comparison| &comparison.edits)
        .collect();
    assert!(
        edits
            .iter()
            .any(|edit| matches!(edit, SourceEdit::Delete { .. } | SourceEdit::Insert { .. })),
        "{edits:#?}"
    );
    assert!(
        !edits
            .iter()
            .any(|edit| matches!(edit, SourceEdit::Indentation { .. })),
        "{edits:#?}"
    );
}

#[test]
fn verification_rejects_missing_or_misattributed_fragments() {
    use reweave_engine::verify_diff;
    let files = [("a.rs", "fn first() {}\nfn second() {}\n")];
    let mut diff = run(&files, &files);
    let mut missing = diff.clone();
    missing.comparisons.pop();
    assert!(!verify_diff(&missing).complete);
    let header = diff
        .comparisons
        .iter_mut()
        .find(|unit| unit.owner == ComparisonOwner::Match(MatchId(0)))
        .unwrap();
    header.owner = ComparisonOwner::Match(MatchId(1));
    assert!(!verify_diff(&diff).complete);
}
