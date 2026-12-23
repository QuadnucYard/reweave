//! Review inventory across snapshots.

use super::*;

#[test]
fn empty_binary_and_symlink_entries_keep_exact_coverage() {
    let empty = SourceFile::new(RepoPath::new("empty.rs").unwrap(), Vec::new());
    let binary = SourceFile::new(RepoPath::new("data.bin").unwrap(), vec![0u8, 1, 2, 3]);
    let mut symlink = SourceFile::new(RepoPath::new("link").unwrap(), b"target-old".to_vec());
    symlink.kind = EntryKind::Symlink;
    let old = extract(
        vec![
            empty.clone(),
            symlink.clone(),
            SourceFile::new(
                RepoPath::new("gone.rs").unwrap(),
                b"fn gone() {}\n".to_vec(),
            ),
        ],
        &ProfileSet::builtin().unwrap(),
    );
    let mut symlink_new = symlink.clone();
    symlink_new.bytes = b"target-new".to_vec().into();
    let new = extract(
        vec![empty, binary, symlink_new],
        &ProfileSet::builtin().unwrap(),
    );
    let diff = diff(old, new, &MatchOptions::default()).unwrap();
    assert!(diff.coverage.complete, "{:?}", diff.coverage.errors);
    assert!(diff.changes.iter().any(|change| change.properties.deleted));
}

#[test]
fn huge_flat_file_uses_bounded_gap_alignment() {
    const COUNT: usize = 1100;
    let old: String = (0..COUNT)
        .map(|index| format!("fn unique_{index}(x: u64) -> u64 {{ x + {index} }}\n"))
        .collect();
    let mut new = old.clone();
    new.push_str("fn appended() -> bool { true }\n");
    let diff = run(&[("src/all.rs", &old)], &[("src/all.rs", &new)]);
    assert!(diff.matches.len() >= COUNT, "{}", diff.matches.len());
    assert!(
        diff.diagnostics.iter().any(|diagnostic| diagnostic
            .message
            .contains("bounded positional gap alignment")),
        "{:?}",
        diff.diagnostics
    );
}

#[test]
fn over_broad_candidate_buckets_are_reported_and_bounded() {
    const COUNT: usize = 200;
    let source: String = (0..COUNT)
        .map(|index| format!("fn item_{index}() -> bool {{ true }}\n"))
        .collect();
    let mut changed = source.clone();
    changed.push_str("// edited\n");
    let diff = run(&[("src/all.rs", &source)], &[("src/all.rs", &changed)]);
    assert_eq!(diff.matches.len(), COUNT);
    assert!(
        diff.diagnostics
            .iter()
            .any(|diagnostic| diagnostic.message.contains("over-broad feature buckets")),
        "{:?}",
        diff.diagnostics
    );
}

#[test]
fn byte_identical_file_keeps_its_own_continuation() {
    let old = [("b.rs", "fn f() { X }\n"), ("z.rs", "fn f() { X }\n")];
    let new = [("b.rs", ""), ("z.rs", "fn f() { X }\n")];
    let diff = run(&old, &new);
    let z_match = diff
        .matches
        .iter()
        .find(|entry| diff.old.file(diff.old.file_of(entry.old)).path.as_str() == "z.rs")
        .expect("z.rs entity should continue");
    assert_eq!(
        diff.new.file(diff.new.file_of(z_match.new)).path.as_str(),
        "z.rs"
    );
    let b_change = diff
        .changes
        .iter()
        .find(|change| change.old_path.as_deref() == Some("b.rs"))
        .expect("b.rs deletion should be reported");
    assert!(b_change.properties.deleted);
}

fn manual_forest(path: &str, source: &str) -> SourceForest {
    let len = source.len() as u64;
    let file = SourceFile::new(RepoPath::new(path).unwrap(), source.as_bytes().to_vec());
    let root_id = EntityId(0);
    let entity_id = EntityId(1);
    let mut root = file_root(FileId(0), len);
    root.layout = vec![SourcePart::Child(entity_id)];
    let mut entity = Entity {
        category: EntityCategory::Callable,
        role: MatchRole::Global,
        syntax_kind: "function_item".into(),
        name: Some("f".into()),
        name_span: Some(ByteRange::new(3, 4)),
        parent: Some(root_id),
        owner: None,
        extent: EntityExtent {
            core: ByteRange::new(0, len),
            full: ByteRange::new(0, len),
            header: None,
            body: None,
        },
        layout: vec![SourcePart::Fragment(ByteRange::new(0, len))],
    };
    entity.name_span = Some(ByteRange::new(3, 4));
    let tokens = vec![
        Token {
            range: ByteRange::new(0, 2),
            class: TokenClass::Keyword,
        },
        Token {
            range: ByteRange::new(3, 4),
            class: TokenClass::Identifier,
        },
        Token {
            range: ByteRange::new(4, 5),
            class: TokenClass::Punct,
        },
        Token {
            range: ByteRange::new(5, 6),
            class: TokenClass::Punct,
        },
        Token {
            range: ByteRange::new(7, 8),
            class: TokenClass::Punct,
        },
        Token {
            range: ByteRange::new(8, 9),
            class: TokenClass::Punct,
        },
    ];
    SourceForest::new(
        vec![file],
        vec![root_id],
        vec![root, entity],
        vec![tokens],
        Vec::new(),
    )
}

#[test]
fn entities_from_different_file_types_never_match() {
    let source = "fn f() {}";
    let old = manual_forest("a.rs", source);
    let new = manual_forest("a.py", source);
    let matching = correspond(&old, &new, &MatchOptions::default());
    assert!(matching.matches.is_empty(), "{:#?}", matching.matches);

    let same_type = manual_forest("b.rs", source);
    let matching = correspond(&old, &same_type, &MatchOptions::default());
    assert_eq!(matching.matches.len(), 1);
}

#[test]
fn associated_types_follow_their_impl_container() {
    let diff = run(
        &[(
            "src/old.rs",
            "impl A { type Item = u8; }\nimpl B { type Item = u8; }\n",
        )],
        &[
            ("src/old.rs", "impl A { type Item = u8; }\n"),
            ("src/new.rs", "impl B { type Item = u8; }\n"),
        ],
    );
    let mut owners = Vec::new();
    for entry in &diff.matches {
        if diff.old.entity_name(entry.old) == Some("Item") {
            let old_parent = diff.old.parent(entry.old).unwrap();
            let new_parent = diff.new.parent(entry.new).unwrap();
            owners.push((
                diff.old.entity(old_parent).owner.clone(),
                diff.new.entity(new_parent).owner.clone(),
            ));
        }
    }
    owners.sort();
    assert_eq!(
        owners,
        vec![
            (Some("A".into()), Some("A".into())),
            (Some("B".into()), Some("B".into()))
        ],
        "{owners:?}"
    );
}
