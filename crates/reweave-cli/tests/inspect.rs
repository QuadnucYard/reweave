//! Exercise inspection on live inputs through the installed command interface.

use std::{fs, path::Path, process::Command};

use serde_json::{Value, from_slice};
use tempfile::tempdir;

fn inspect(path: &Path, args: &[&str]) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_reweave"))
        .arg("inspect")
        .arg(path)
        .arg("--json")
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{:?}",
        String::from_utf8_lossy(&output.stderr)
    );
    from_slice(&output.stdout).unwrap()
}

#[test]
fn p03_inspect_records_full_layout_tokens_and_scope() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    for sub in ["target", ".git"] {
        fs::create_dir(root.join(sub)).unwrap();
        fs::write(root.join(sub).join("ignored"), []).unwrap();
    }
    fs::write(root.join("empty"), []).unwrap();
    fs::write(
        root.join("parser.rs"),
        "//! Inner\n/// doc\n#[inline]\nfn parse_expr() { /* note */ }\n",
    )
    .unwrap();
    assert_eq!(inspect(root, &[])["files"].as_array().unwrap().len(), 3);
    let report = inspect(root, &["--scope", "review", "--exclude", "empty"]);
    assert_eq!(report["policy"], "review-v1");
    assert_eq!(report["verification"]["complete"], true);
    assert_eq!(report["scope"]["excluded"].as_array().unwrap().len(), 3);
    let file = &report["files"][0];
    let function = &file["entities"][1];
    assert_eq!(function["name"], "parse_expr");
    assert_eq!(function["role"], "global");
    assert_eq!(function["parent"], 0);
    assert_eq!(function["full"]["start"], 10);
    assert_eq!(function["core"]["start"], 28);
    assert_eq!(file["entities"][0]["layout"][1]["child"], 1);
    assert_eq!(
        file["tokens"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|t| t["class"] == "comment")
            .count(),
        3
    );
}

#[cfg(unix)]
#[test]
fn dangling_link_is_literal_in_both_capture_modes() {
    use std::os::unix::fs::symlink;
    let dir = tempdir().unwrap();
    let link = dir.path().join("missing.rs");
    symlink("absent", &link).unwrap();
    for path in [dir.path(), &link] {
        let file = &inspect(path, &[])["files"][0];
        assert_eq!(file["kind"], "symlink");
        assert_eq!(file["len"], 6);
    }
}
