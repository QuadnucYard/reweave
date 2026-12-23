//! Check entities in terminal output.

use super::*;

#[test]
fn entity_view_shows_move_and_exact_deleted_comment() {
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
    let output = terminal(&diff, &TerminalOptions::default());
    assert!(output.contains("parse_expr"), "{output}");
    assert!(output.contains("moved"), "{output}");
    assert!(output.contains("-/// Parse an expression."), "{output}");
    assert!(output.contains("coverage: complete"), "{output}");
}

#[test]
fn residual_file_source_is_visible() {
    let diff = run(
        &[("src/a.rs", "fn keep() {}\n\n// TODO remove\n")],
        &[("src/a.rs", "fn keep() {}\n")],
    );
    let output = terminal(&diff, &TerminalOptions::default());
    assert!(output.contains("residual source"), "{output}");
    assert!(output.contains("-// TODO remove"), "{output}");
}

#[test]
fn pure_moves_can_be_filtered_out() {
    let diff = run(
        &[(
            "src/a.rs",
            "fn untouched_move() { helper(); }\nfn edited() -> u64 {\n    let first = 1;\n    let second = 2;\n    let third = 3;\n    first + second + third\n}\n",
        )],
        &[
            (
                "src/a.rs",
                "fn edited() -> u64 {\n    let first = 9;\n    let second = 2;\n    let third = 3;\n    first + second + third\n}\n",
            ),
            ("src/b.rs", "fn untouched_move() { helper(); }\n"),
        ],
    );
    let all = terminal(&diff, &TerminalOptions::default());
    assert!(all.contains("untouched_move"), "{all}");
    let filtered = terminal(
        &diff,
        &TerminalOptions {
            exclude_pure_moves: true,
            ..TerminalOptions::default()
        },
    );
    assert!(!filtered.contains("untouched_move"), "{filtered}");
    assert!(filtered.contains("edited"), "{filtered}");
    assert!(
        filtered.contains("filtered: 1 content-unchanged move"),
        "{filtered}"
    );
}

#[test]
fn consecutive_imports_render_as_one_block() {
    let diff = run(
        &[(
            "src/a.rs",
            "use std::fmt;\nuse std::io;\nuse std::mem;\n\nfn f() {}\n",
        )],
        &[(
            "src/a.rs",
            "use std::fmt;\nuse std::io::{self, Read};\nuse std::mem;\nuse std::path::Path;\n\nfn f() {}\n",
        )],
    );
    let output = terminal(&diff, &TerminalOptions::default());
    assert_eq!(output.matches("~ imports").count(), 1, "{output}");
    assert_eq!(output.matches("~ std").count(), 1, "{output}");
    assert!(output.contains("use std::io"), "{output}");
    assert!(output.contains("+use std::path::Path;"), "{output}");
    assert!(!output.contains("-use std::mem;"), "{output}");
    assert!(!output.contains("- import imports  [deleted]"), "{output}");
}

#[test]
fn import_sources_stay_distinct_inside_one_section() {
    let diff = run(
        &[(
            "src/a.rs",
            "use alpha::{A, B};\nuse beta::One;\nuse gamma::X;\n\nfn f() {}\n",
        )],
        &[(
            "src/a.rs",
            "use alpha::A;\nuse beta::Two;\nuse gamma::X;\n\nfn f() {}\n",
        )],
    );
    let output = terminal(&diff, &TerminalOptions::default());
    assert_eq!(output.matches("~ imports  [1/1]").count(), 1, "{output}");
    assert!(output.contains("[source 1/2]"), "{output}");
    assert!(output.contains("[source 2/2]"), "{output}");
    let alpha = output.find("~ alpha").expect("alpha source section");
    let beta = output.find("~ beta").expect("beta source section");
    assert!(alpha < beta, "{output}");
    let alpha_block = &output[alpha..beta];
    assert!(alpha_block.contains("-use alpha::{A, B};"), "{output}");
    assert!(alpha_block.contains("+use alpha::A;"), "{output}");
    assert!(!alpha_block.contains("beta"), "{output}");
}

#[test]
fn comments_are_diffed_before_the_function_header() {
    let old = "/// Old summary.\n/// Old details.\nfn compute(value: u32) -> u32 {\n    let first = value;\n    let second = 1;\n    let third = 2;\n    first + second + third\n}\n";
    let new = "/// New summary.\n/// New details.\n/// More details.\nfn compute(value: u64, extra: u64) -> u64 {\n    let first = value;\n    let second = extra;\n    let third = 2;\n    first + second + third\n}\n";
    let diff = run(&[("src/a.rs", old)], &[("src/a.rs", new)]);
    let output = terminal(&diff, &TerminalOptions::default());
    let old_comment = output.find("-/// Old summary.").expect("old comment");
    let new_comment = output.find("+/// New summary.").expect("new comment");
    let old_header = output.find("-fn compute(value: u32)").expect("old header");
    let new_header = output
        .find("+fn compute(value: u64, extra: u64)")
        .expect("new header");
    assert!(old_comment < new_comment, "{output}");
    assert!(new_comment < old_header, "{output}");
    assert!(old_header < new_header, "{output}");
}

#[test]
fn variant_fields_do_not_overlap_variant_boundaries() {
    let old = "enum Sample {\n    Named {\n        first: u32,\n        second: u32,\n    },\n}\n";
    let new = "enum Sample {\n    Named {\n        first: u64,\n        second: u32,\n        third: u32,\n    },\n}\n";
    let diff = run(&[("src/a.rs", old)], &[("src/a.rs", new)]);
    let output = terminal(&diff, &TerminalOptions::default());
    assert!(output.contains("Named"), "{output}");
}

#[test]
fn deleted_import_source_header_is_not_rendered_as_deleted_content() {
    let diff = run(
        &[("src/a.rs", "use alpha::Item;\n\nfn f() {}\n")],
        &[("src/a.rs", "fn f() {}\n")],
    );
    let output = terminal(
        &diff,
        &TerminalOptions {
            color: true,
            ..TerminalOptions::default()
        },
    );
    assert!(output.contains("\u{1b}[1malpha\u{1b}[0m"), "{output}");
    assert!(!output.contains("\u{1b}[31malpha"), "{output}");
    assert!(output.contains("\u{1b}[31m-\u{1b}[0m"), "{output}");
}

#[test]
fn boundary_only_container_changes_are_not_presented() {
    let old = "impl Sample {\n    fn a() {}\n}\n";
    let new = "impl Sample {\n\n    fn a() {}\n}\n";
    let diff = run(&[("src/a.rs", old)], &[("src/a.rs", new)]);
    let output = terminal(&diff, &TerminalOptions::default());
    assert!(!output.contains("container Sample"), "{output}");
    assert!(output.contains("no entity changes"), "{output}");
}

#[test]
fn blank_only_residual_file_changes_are_not_presented() {
    let diff = run(
        &[("src/a.txt", "alpha\n\n")],
        &[("src/a.txt", "alpha\n\n\n")],
    );
    let output = terminal(&diff, &TerminalOptions::default());
    assert!(!output.contains("residual source"), "{output}");
    assert!(!output.contains("+ file src/a.txt"), "{output}");
    assert!(output.contains("no entity changes"), "{output}");
}

#[test]
fn added_type_does_not_show_field_separators_as_content() {
    let new =
        "pub struct SemanticInputs<'a> {\n    pub first: &'a u32,\n    pub second: &'a u32,\n}\n";
    let diff = run(&[], &[("src/a.rs", new)]);
    let output = terminal(&diff, &TerminalOptions::default());
    assert!(output.contains("pub first"), "{output}");
    assert!(!output.contains("+,\n"), "{output}");
    assert!(!output.contains("+\n"), "{output}");
}

#[test]
fn retained_original_and_copy_do_not_compete_for_primary_ownership() {
    let retained = "fn original() { step(); }\n";
    for edited in [retained, "fn original() { step(); }\nfn other() {}\n"] {
        let diff = run(
            &[("a.rs", retained)],
            &[("a.rs", edited), ("b.rs", retained)],
        );
        let primary = diff.matches.first().unwrap();
        assert_eq!(diff.matches.len(), 1);
        assert_eq!(
            diff.new.file(diff.new.file_of(primary.new)).path.as_str(),
            "a.rs"
        );
        let copy = diff
            .changes
            .iter()
            .find(|c| c.new_path.as_deref() == Some("b.rs"))
            .unwrap();
        assert!(copy.is_addition() && copy.match_id.is_none());
        assert_eq!(copy.possible_copy_of, Some(primary.old));
        assert!(terminal(&diff, &Default::default()).contains("possible copy of a.rs"));
    }
}

#[test]
fn split_and_consolidation_count_subtrees_and_include_the_retained_part() {
    let together = [("a.rs", "fn stay() {}\nstruct Moved { x: u8, y: u8 }\n")];
    let apart = [
        ("a.rs", "fn stay() {}\n"),
        ("b.rs", "struct Moved { x: u8, y: u8 }\n"),
    ];
    let options = TerminalOptions {
        relocations: true,
        ..Default::default()
    };
    let forward = run(&together, &apart);
    assert_eq!(forward.splits.len(), 1);
    assert_eq!(forward.splits[0].total, 2);
    let text = terminal(&forward, &options);
    assert!(
        text.contains("split of continuing children in a.rs") && text.contains("1/2 retained"),
        "{text}"
    );
    let backward = run(&apart, &together);
    assert!(backward.splits.is_empty());
    assert_eq!(backward.consolidations.len(), 1);
    assert_eq!(backward.consolidations[0].total, 2);
    assert!(terminal(&backward, &options).contains("consolidation of continuing children in a.rs"));
}

#[test]
fn meaningful_delimiters_stay_visible_in_residual_source() {
    let diff = run(&[("data.txt", "(\n")], &[("data.txt", ")\n")]);
    let text = terminal(&diff, &Default::default());
    assert!(text.contains("-(") && text.contains("+)"), "{text}");
}
