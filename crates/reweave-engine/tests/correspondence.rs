//! Independent ground truth for assignment and ambiguity.

use reweave_engine::{Engine, MatchOptions, correspond};
use reweave_model::Snapshot;

#[test]
fn f05_identical_twins_without_an_anchor_are_ambiguous() {
    let mut engine = Engine::new().unwrap();
    let tree = |a: &str, b: &str| {
        Snapshot::from_texts([(a, "fn same() {}"), (b, "fn same() {}")]).unwrap()
    };
    let old = engine.inspect(&tree("a.rs", "b.rs"));
    let new = engine.inspect(&tree("c.rs", "d.rs"));
    for strict in [true, false] {
        let result = correspond(
            &old,
            &new,
            &MatchOptions {
                strict,
                ..Default::default()
            },
        );
        assert!(result.matches.is_empty(), "{:?}", result.matches);
        assert_eq!(result.alternatives.len(), 4);
    }
}

#[test]
fn p04_field_follows_its_declaration_across_type_and_file_boundaries() {
    let mut engine = Engine::new().unwrap();
    let old = engine.inspect(
        &Snapshot::from_texts([
            ("a.rs", "struct Alpha { x: Code, y: bool }"),
            ("b.rs", "struct Beta { z: i32 }"),
        ])
        .unwrap(),
    );
    let new = engine.inspect(
        &Snapshot::from_texts([
            ("a.rs", "struct Alpha { y: bool }"),
            ("b.rs", "struct Beta { z: i32, x: Code }"),
        ])
        .unwrap(),
    );
    let result = correspond(&old, &new, &MatchOptions::default());
    let field = result
        .matches
        .iter()
        .find(|m| old.entity_name(m.old) == Some("x"))
        .unwrap();
    assert_eq!(
        new.entity_name(new.parent(field.new).unwrap()),
        Some("Beta")
    );
}
