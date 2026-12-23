//! Integration checks for ownership.

use reweave_model::{
    ByteRange, Entity, EntityCategory, EntityId, FileId, MatchRole, RepoPath, SourceFile,
    SourceForest, SourcePart,
    entity::{EntityExtent, Token},
    forest::file_root,
    verify::verify_forest,
};

fn callable(name: &str, full: ByteRange) -> Entity {
    Entity {
        category: EntityCategory::Callable,
        role: MatchRole::Global,
        syntax_kind: "function_item".into(),
        name: Some(name.into()),
        name_span: None,
        parent: None,
        owner: None,
        extent: EntityExtent {
            core: full,
            full,
            header: None,
            body: None,
        },
        layout: vec![SourcePart::Fragment(full)],
    }
}

#[test]
fn reconstruction_is_exact_and_layout_partitions_file() {
    let text = b"head\nfn a() {}\ntail\n";
    let file = SourceFile::new(RepoPath::new("a.rs").unwrap(), text.to_vec());
    let root_id = EntityId(0);
    let entity_id = EntityId(1);

    let mut root = file_root(FileId(0), text.len() as u64);
    root.layout = vec![
        SourcePart::Fragment(ByteRange::new(0, 5)),
        SourcePart::Child(entity_id),
        SourcePart::Fragment(ByteRange::new(14, 20)),
    ];

    let mut entity = callable("a", ByteRange::new(5, 14));
    entity.parent = Some(root_id);

    let forest = SourceForest::new(
        vec![file],
        vec![root_id],
        vec![root, entity],
        vec![Vec::<Token>::new()],
        Vec::new(),
    );

    assert!(
        verify_forest(&forest).is_empty(),
        "{:?}",
        verify_forest(&forest)
    );
    assert_eq!(forest.reconstruct(FileId(0)), text);
    assert_eq!(
        forest.inner_gaps(entity_id),
        vec![Some(ByteRange::new(5, 14))]
    );
    assert_eq!(
        forest.inner_gaps(root_id),
        vec![Some(ByteRange::new(0, 5)), Some(ByteRange::new(14, 20))]
    );
}

#[test]
fn crossing_extents_are_reported() {
    let text = b"0123456789abcdef";
    let file = SourceFile::new(RepoPath::new("a.rs").unwrap(), text.to_vec());
    let root_id = EntityId(0);
    let mut root = file_root(FileId(0), text.len() as u64);
    root.layout = vec![SourcePart::Child(EntityId(1))];

    let mut first = callable("first", ByteRange::new(0, 10));
    first.parent = Some(root_id);
    let mut second = callable("second", ByteRange::new(5, 15));
    second.parent = Some(root_id);

    // Deliberately inconsistent layout to exercise the verifier.
    let forest = SourceForest::new(
        vec![file],
        vec![root_id],
        vec![root, first, second],
        vec![Vec::<Token>::new()],
        Vec::new(),
    );

    let errors = verify_forest(&forest);
    assert!(
        errors.iter().any(|error| error.message.contains("crosses")),
        "{errors:?}"
    );
}
#[test]
fn reject_zero_width_and_repeated_child_slots() {
    let mut root = file_root(FileId(0), 0);
    root.layout = vec![SourcePart::Child(EntityId(1)); 2];
    let mut child = callable("empty", ByteRange::empty_at(0));
    child.layout.clear();
    child.parent = Some(EntityId(0));
    let forest = SourceForest::new(
        vec![SourceFile::new(RepoPath::new("empty.rs").unwrap(), vec![])],
        vec![EntityId(0)],
        vec![root, child],
        vec![vec![]],
        vec![],
    );
    let errors = verify_forest(&forest);
    for expected in ["empty declaration", "twice"] {
        assert!(
            errors.iter().any(|error| error.message.contains(expected)),
            "{errors:?}"
        );
    }
}
