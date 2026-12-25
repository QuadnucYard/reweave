//! Independent consumers of the JSON review format.

use serde_json::{Value, from_slice, json};

use super::*;

#[test]
fn diff_json_reports_global_move_and_coverage() {
    let old = tempdir().unwrap();
    let new = tempdir().unwrap();
    write(
        old.path(),
        "src/parser.rs",
        "fn parse_stmt() -> Stmt { Stmt::Empty }\nfn parse_expr() -> Expr { Expr::Unit }\n",
    );
    write(
        new.path(),
        "src/parser.rs",
        "fn parse_expr() -> Expr { Expr::Unit }\n",
    );
    write(
        new.path(),
        "src/grammar.rs",
        "fn parse_stmt() -> Stmt { Stmt::Empty }\n",
    );

    let output = from_to(old.path(), new.path())
        .args(["--format", "json", "--self-contained"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["coverage"]["complete"], true);
    let matches = value["matches"].as_array().unwrap();
    assert!(matches.len() >= 2, "{matches:#?}");
    let moved = value["changes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|change| change["old_name"] == "parse_stmt")
        .unwrap();
    assert_eq!(moved["properties"]["relocated"], true);
    assert_eq!(moved["properties"]["modified"], false);
    let old_files = value["snapshots"]["old"]["files"].as_array().unwrap();
    assert!(old_files.iter().any(|file| file["text"].as_str().is_some()));
}

#[test]
fn unchanged_files_keep_stable_identities_and_remain_searchable() {
    let old = tempdir().unwrap();
    let new = tempdir().unwrap();
    write(
        old.path(),
        "src/stable.rs",
        "fn stable() -> bool { true }\n",
    );
    write(old.path(), "src/changed.rs", "fn changed() -> u64 { 1 }\n");
    write(
        new.path(),
        "src/stable.rs",
        "fn stable() -> bool { true }\n",
    );
    write(new.path(), "src/changed.rs", "fn changed() -> u64 { 2 }\n");

    let output = from_to(old.path(), new.path())
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["coverage"]["complete"], true);
    let changes = value["changes"].as_array().unwrap();
    assert!(
        changes
            .iter()
            .any(|change| change["old_path"] == "src/stable.rs"
                && change["new_path"] == "src/stable.rs"
                && change["properties"]["modified"] == false)
    );
    assert!(
        changes
            .iter()
            .any(|change| change["old_path"] == "src/changed.rs")
    );
}

#[test]
fn p08_encodings_preserve_the_same_binary_and_text_inputs() {
    let a = tempdir().unwrap();
    let b = tempdir().unwrap();
    std::fs::write(a.path().join("data"), [0, 255, 2]).unwrap();
    write(b.path(), "lib.rs", "fn f() {}\r\n");
    let review = |extra: &[&str]| {
        let out = from_to(a.path(), b.path())
            .args(["--format", "json", "--color", "always", "--pager", "always"])
            .args(extra)
            .env("REWEAVE_PAGER", "false")
            .output()
            .unwrap();
        assert!(out.status.success(), "{:?}", out.stderr);
        assert!(out.stdout.ends_with(b"\n") && !out.stdout.contains(&27));
        assert_eq!(
            out.stdout.iter().filter(|&&b| b == b'\n').count() > 1,
            extra.contains(&"--pretty")
        );
        from_slice::<Value>(&out.stdout).unwrap()
    };
    let report = review(&["--self-contained"]);
    assert_eq!(report, review(&["--pretty", "--self-contained"]));
    assert_eq!(report["schema_version"], 2);
    assert_eq!(report["metadata"]["tool"], "reweave");
    assert_eq!(report["metadata"]["policy"], "review-v1");
    assert_eq!(
        report["metadata"]["languages"],
        json!(["rust", "javascript", "typescript", "tsx", "python", "typst"])
    );
    assert_eq!(
        report["snapshots"]["old"]["files"][0]["bytes"],
        json!([0, 255, 2])
    );
    assert_eq!(
        report["snapshots"]["new"]["files"][0]["text"],
        "fn f() {}\r\n"
    );
    assert_eq!(report["snapshots"]["new"]["entities"][1]["name"], "f");
    let compact = review(&[]);
    assert!(
        compact["snapshots"]["old"]["files"][0]
            .get("bytes")
            .is_none()
    );
    assert_eq!(report["comparisons"], compact["comparisons"]);
    assert_eq!(review(&["--no-verify"])["coverage"]["complete"], false);
}

#[test]
fn p08_reject_filtered_json_and_json_flags_in_text_mode() {
    let a = tempdir().unwrap();
    for flags in [
        &["--pretty"][..],
        &["--self-contained"],
        &["--format", "json", "--path", "*.rs"],
        &["--format", "json", "--exclude-pure-moves"],
    ] {
        let result = from_to(a.path(), a.path()).args(flags).output().unwrap();
        assert_eq!(result.status.code(), Some(1));
        assert!(result.stdout.is_empty());
    }
}
