//! F15 combines a renamed struct, moving methods and lost source.

use std::{
    fs,
    path::{Path, PathBuf},
};

use reweave_engine::{Engine, MatchOptions};
use reweave_model::{RepoPath, Scope, Snapshot, SourceEdit, SourceFile};
use serde_json::Value;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/correspondence")
        .join(name)
}

fn load(root: &Path) -> Snapshot {
    let mut files = Vec::new();
    for entry in fs::read_dir(root.join("src")).unwrap() {
        let path = entry.unwrap().path();
        let name = RepoPath::new(format!(
            "src/{}",
            path.file_name().unwrap().to_str().unwrap()
        ))
        .unwrap();
        files.push(SourceFile::new(name, fs::read(path).unwrap()));
    }
    Snapshot::new("fixture", Scope::default(), files).unwrap()
}

#[test]
fn parser_reorg_fixture_matches_ground_truth() {
    let root = fixture("parser_reorg");
    let old = load(&root.join("old"));
    let new = load(&root.join("new"));
    let diff = Engine::new()
        .unwrap()
        .compare(&old, &new, &MatchOptions::default())
        .unwrap();
    assert!(diff.coverage.complete, "{:?}", diff.coverage.errors);

    let split = diff
        .splits
        .iter()
        .find(|s| diff.old.entity(s.parent).is_root())
        .unwrap();
    // The two types and the three methods leaving the old impl move independently.
    assert_eq!(split.total, 5);
    let counts = split
        .groups
        .iter()
        .map(|group| {
            (
                diff.new.file(diff.new.file_of(group.parent)).path.as_str(),
                group.matches.len(),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        counts,
        [
            ("src/cursor.rs", 2),
            ("src/stmt.rs", 1),
            ("src/types.rs", 2)
        ]
    );

    let expected: Value =
        serde_json::from_slice(&std::fs::read(root.join("expected.json")).unwrap()).unwrap();

    for mapping in expected["matches"].as_array().unwrap() {
        let old_name = mapping["old"].as_str().unwrap();
        let new_name = mapping["new"].as_str().unwrap();
        let change = diff
            .changes
            .iter()
            .find(|change| change.old_name.as_deref() == Some(old_name))
            .unwrap_or_else(|| panic!("missing change for `{old_name}`"));
        assert_eq!(change.new_name.as_deref(), Some(new_name), "{change:#?}");
        assert!(change.match_id.is_some(), "`{old_name}` was not matched");
        for property in ["relocated", "renamed", "modified"] {
            if let Some(expected) = mapping[property].as_bool() {
                let actual = match property {
                    "relocated" => change.properties.relocated,
                    "renamed" => change.properties.renamed,
                    "modified" => change.properties.modified,
                    _ => unreachable!(),
                };
                assert_eq!(actual, expected, "`{old_name}` {property}: {change:#?}");
            }
        }
    }

    for name in expected["added"].as_array().unwrap() {
        let name = name.as_str().unwrap();
        assert!(
            diff.changes
                .iter()
                .any(|change| change.new_name.as_deref() == Some(name) && change.properties.added),
            "`{name}` is not reported as added: {:#?}",
            diff.changes
        );
    }
    for name in expected["deleted"].as_array().unwrap() {
        let name = name.as_str().unwrap();
        assert!(
            diff.changes.iter().any(|change| {
                change.old_name.as_deref() == Some(name) && change.properties.deleted
            }),
            "`{name}` is not reported as deleted: {:#?}",
            diff.changes
        );
    }

    let reordered_names: Vec<&str> = expected["reordered_any"]
        .as_array()
        .unwrap()
        .iter()
        .map(|name| name.as_str().unwrap())
        .collect();
    assert!(
        diff.changes.iter().any(|change| {
            change.properties.reordered
                && change
                    .new_name
                    .as_deref()
                    .is_some_and(|name| reordered_names.contains(&name))
        }),
        "no variant reorder was reported: {:#?}",
        diff.changes
    );

    let mut deleted_text = String::new();
    for comparison in &diff.comparisons {
        for edit in &comparison.edits {
            if let SourceEdit::Delete { old } = edit {
                deleted_text.push_str(&String::from_utf8_lossy(
                    &diff.old.file(old.span.file).bytes[old.span.range.as_usize()],
                ));
                deleted_text.push('\n');
            }
        }
    }
    for needle in expected["deleted_text"].as_array().unwrap() {
        let needle = needle.as_str().unwrap();
        assert!(
            deleted_text.contains(needle),
            "missing deletion `{needle}` in:\n{deleted_text}"
        );
    }
}
