//! Review movement across snapshots.

use super::*;

#[test]
fn pure_cross_file_move_is_one_continuing_entity() {
    let diff = run(
        &[(
            "src/parser.rs",
            "fn parse_stmt() -> Stmt { Stmt::Empty }\nfn parse_expr() -> Expr { Expr::Unit }\n",
        )],
        &[
            ("src/parser.rs", "fn parse_expr() -> Expr { Expr::Unit }\n"),
            (
                "src/grammar.rs",
                "fn parse_stmt() -> Stmt { Stmt::Empty }\n",
            ),
        ],
    );
    assert_eq!(diff.matches.len(), 2, "{:#?}", diff.matches);
    let entry = match_for(&diff, "parse_stmt");
    let change = change(&diff, "parse_stmt");
    assert!(change.properties.relocated);
    assert!(!change.properties.modified);
    assert!(edits_text(&diff, entry.id).is_empty());
    assert!(diff.changes.iter().all(|change| {
        !(change.new_name.as_deref() == Some("parse_stmt") && change.properties.added)
    }));
}

#[test]
fn move_with_deleted_comment_and_attribute_reports_exact_deletions() {
    let diff = run(
        &[(
            "src/parser.rs",
            "/// Parse an expression.\n#[inline]\nfn parse_expr() -> Expr { Expr::Unit }\n",
        )],
        &[
            ("src/parser.rs", "fn recover() {}\n"),
            ("src/cursor.rs", "fn parse_expr() -> Expr { Expr::Unit }\n"),
        ],
    );
    let entry = match_for(&diff, "parse_expr");
    let change = change(&diff, "parse_expr");
    assert!(change.properties.relocated);
    assert!(change.properties.modified);
    let edits = edits_text(&diff, entry.id);
    assert!(
        edits
            .iter()
            .any(|line| line.contains("/// Parse an expression.")),
        "{edits:?}"
    );
    assert!(
        edits.iter().any(|line| line.contains("#[inline]")),
        "{edits:?}"
    );
}

#[test]
fn renamed_struct_matches_by_structure_and_members() {
    let diff = run(
        &[(
            "src/parser.rs",
            "struct Parser {\n    tokens: Vec<Token>,\n}\n",
        )],
        &[(
            "src/parser.rs",
            "struct Cursor {\n    tokens: Vec<Token>,\n}\n",
        )],
    );
    let entry = match_for(&diff, "Cursor");
    let change = change(&diff, "Parser");
    assert!(change.properties.renamed);
    assert!(!change.properties.relocated);
    assert_eq!(entry.old, change.old.unwrap());
}

#[test]
fn enum_reorder_keeps_enum_and_variants_with_explicit_order_change() {
    let diff = run(
        &[(
            "src/types.rs",
            "enum Type { Named(Name), Tuple(Vec<Type>) }\n",
        )],
        &[(
            "src/types.rs",
            "enum Type { Tuple(Vec<Type>), Named(Name) }\n",
        )],
    );
    let enum_match = match_for(&diff, "Type");
    assert_eq!(diff.new.entity_name(enum_match.new), Some("Type"));
    for name in ["Named", "Tuple"] {
        let entry = match_for(&diff, name);
        assert_eq!(entry.state, MatchState::Strong);
    }
    let reordered: Vec<&str> = diff
        .changes
        .iter()
        .filter(|change| change.properties.reordered)
        .filter_map(|change| change.new_name.as_deref())
        .collect();
    assert_eq!(reordered.len(), 1, "{:?}", diff.changes);
    assert!(["Named", "Tuple"].contains(&reordered[0]));
}

#[test]
fn method_matches_independently_of_renamed_impl() {
    let diff = run(
        &[(
            "src/parser.rs",
            "impl Parser {\n    fn helper(&self) { self.run() }\n}\nimpl Other {\n    fn keeper(&self) {}\n}\n",
        )],
        &[(
            "src/parser.rs",
            "impl Parser {\n    fn keeper(&self) {}\n}\nimpl Cursor {\n    fn helper(&self) { self.run() }\n}\n",
        )],
    );
    let entry = match_for(&diff, "helper");
    assert_eq!(entry.state, MatchState::Strong);
    let old_parent = diff.old.parent(entry.old).unwrap();
    let new_parent = diff.new.parent(entry.new).unwrap();
    assert_eq!(diff.old.entity(old_parent).owner.as_deref(), Some("Parser"));
    assert_eq!(diff.new.entity(new_parent).owner.as_deref(), Some("Cursor"));
    let change = change(&diff, "helper");
    assert!(!change.properties.modified);
}

#[test]
fn move_with_body_edit_keeps_continuation_and_shows_exact_lines() {
    let diff = run(
        &[(
            "src/parser.rs",
            "fn parse_type(&self) -> Type {\n    debug_assert!(self.has_tokens());\n    self.parse_named_type()\n}\n",
        )],
        &[
            ("src/parser.rs", "fn recover() {}\n"),
            (
                "src/types.rs",
                "fn parse_type(&self) -> Type {\n    self.parse_type_expr()\n}\n",
            ),
        ],
    );
    let entry = match_for(&diff, "parse_type");
    assert!(matches!(
        entry.state,
        MatchState::Strong | MatchState::Tentative
    ));
    let change = change(&diff, "parse_type");
    assert!(change.properties.relocated);
    assert!(change.properties.modified);
    let edits = edits_text(&diff, entry.id);
    assert!(
        edits
            .iter()
            .any(|line| line.contains("debug_assert!(self.has_tokens())")),
        "{edits:?}"
    );
    assert!(
        edits
            .iter()
            .any(|line| line.contains("self.parse_type_expr()")),
        "{edits:?}"
    );
}

#[test]
fn renamed_file_inherits_relocation() {
    let diff = run(
        &[("src/parser.rs", "fn helper() {}\n")],
        &[("src/cursor.rs", "fn helper() {}\n")],
    );
    assert_eq!(diff.root_matches.len(), 1);
    let change = change(&diff, "helper");
    assert!(change.properties.inherited_relocation, "{change:#?}");
    assert!(!change.properties.relocated);
}

#[test]
fn identical_snapshots_have_no_changes_or_edits() {
    let diff = run(
        &[(
            "src/a.rs",
            "/// doc\nstruct Parser { tokens: Vec<Token> }\n\nimpl Parser {\n    fn run(&self) {}\n}\n",
        )],
        &[(
            "src/a.rs",
            "/// doc\nstruct Parser { tokens: Vec<Token> }\n\nimpl Parser {\n    fn run(&self) {}\n}\n",
        )],
    );
    assert!(diff.changes.iter().all(|change| {
        !change.properties.added
            && !change.properties.deleted
            && !change.properties.modified
            && !change.properties.renamed
            && !change.properties.reordered
            && !change.properties.relocated
    }));
    for comparison in &diff.comparisons {
        assert!(
            comparison
                .edits
                .iter()
                .all(|edit| matches!(edit, SourceEdit::Equal { .. }))
        );
    }
}

#[test]
fn indistinguishable_boilerplate_abstains() {
    let diff = run(
        &[(
            "src/old.rs",
            "fn first() -> bool { true }\nfn second() -> bool { true }\n",
        )],
        &[(
            "src/new.rs",
            "fn is_ready() -> bool { true }\nfn is_valid() -> bool { true }\n",
        )],
    );
    assert!(diff.matches.is_empty(), "{:#?}", diff.matches);
    assert!(diff.changes.iter().any(|change| change.properties.deleted));
    assert!(diff.changes.iter().any(|change| change.properties.added));
}

#[test]
fn strict_mode_excludes_tentative_matches() {
    let old = forest(&[("src/a.rs", "fn helper(&self) { self.run() }\n")]);
    let new = forest(&[("src/b.rs", "fn helper(&self) { self.run() }\n")]);
    let options = MatchOptions {
        strict: true,
        ..Default::default()
    };
    let diff = diff(old, new, &options).unwrap();
    // Exact source is strong, so this must still match.
    assert_eq!(diff.matches.len(), 1);
    assert_eq!(diff.matches[0].state, MatchState::Strong);
}

#[test]
fn f03_only_two_siblings_need_repositioning() {
    let diff = run(
        &[("a.rs", "enum E { A,B,C,D,E }")],
        &[("a.rs", "enum E { B,C,A,E,D }")],
    );
    assert_eq!(
        diff.changes
            .iter()
            .filter(|c| c.properties.reordered)
            .count(),
        2
    );
}
