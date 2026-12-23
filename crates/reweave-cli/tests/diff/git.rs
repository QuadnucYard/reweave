//! Tracked Git trees from disposable repositories.

use super::*;

fn init(repo: &Path) -> impl Fn(&[&str]) + '_ {
    let run = move |args: &[&str]| {
        let output = Command::new("git")
            .current_dir(repo)
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    };
    run(&["init", "-q"]);
    run(&["config", "user.email", "test@example.invalid"]);
    run(&["config", "user.name", "Test"]);
    run(&["config", "commit.gpgsign", "false"]);
    run(&["config", "core.autocrlf", "false"]);
    run
}

#[test]
fn git_provider_compares_revisions_without_rename_history() {
    let repo = tempdir().unwrap();
    let run = init(repo.path());
    write(
        repo.path(),
        "src/parser.rs",
        "fn parse_stmt() {}\nfn parse_expr() {}\n",
    );
    write(repo.path(), "src/dup_a.rs", "fn duplicate() {}\n");
    write(repo.path(), "src/dup_b.rs", "fn duplicate() {}\n");
    run(&["add", "."]);
    run(&["commit", "-q", "-m", "first"]);
    std::fs::remove_file(repo.path().join("src/parser.rs")).unwrap();
    write(repo.path(), "src/parser.rs", "fn parse_expr() {}\n");
    write(repo.path(), "src/grammar.rs", "fn parse_stmt() {}\n");
    run(&["add", "."]);
    run(&["commit", "-q", "-m", "move"]);

    let output = from_to("HEAD~1", "HEAD")
        .current_dir(repo.path().join("src"))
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
    let old_parser = value["snapshots"]["old"]["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|file| file["path"] == "src/parser.rs")
        .unwrap();
    assert!(
        old_parser["text"].as_str().unwrap().contains("parse_stmt"),
        "duplicate git blobs corrupted snapshot content: {old_parser}"
    );
    let moved = value["changes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|change| change["old_name"] == "parse_stmt")
        .unwrap();
    assert_eq!(moved["properties"]["relocated"], true);
}

#[test]
fn revision_flag_compares_revision_to_its_parent() {
    let repo = tempdir().unwrap();
    let run = init(repo.path());
    write(repo.path(), "src/parser.rs", "fn parser() -> u64 { 1 }\n");
    run(&["add", "."]);
    run(&["commit", "-q", "-m", "first"]);
    write(repo.path(), "src/parser.rs", "fn parser() -> u64 { 2 }\n");
    write(repo.path(), "src/added.rs", "fn added() {}\n");
    run(&["add", "."]);
    run(&["commit", "-q", "-m", "second"]);
    write(repo.path(), "src/parser.rs", "fn parser() -> u64 { 3 }\n");
    write(repo.path(), "src/untracked.rs", "fn untracked() {}\n");

    let output = revision("HEAD")
        .current_dir(repo.path().join("src"))
        .args(["--format", "json", "--self-contained"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let old_files = value["snapshots"]["old"]["files"].as_array().unwrap();
    let old_parser = old_files
        .iter()
        .find(|file| file["path"] == "src/parser.rs")
        .unwrap();
    assert!(
        old_parser["text"].as_str().unwrap().contains('1'),
        "{old_parser}"
    );
    assert!(old_files.iter().all(|file| file["path"] != "src/added.rs"));
    let new_files = value["snapshots"]["new"]["files"].as_array().unwrap();
    let new_parser = new_files
        .iter()
        .find(|file| file["path"] == "src/parser.rs")
        .unwrap();
    assert!(
        new_parser["text"].as_str().unwrap().contains('2'),
        "{new_parser}"
    );
    assert!(!new_parser["text"].as_str().unwrap().contains('3'));
    assert!(new_files.iter().any(|file| file["path"] == "src/added.rs"));
    assert!(
        new_files
            .iter()
            .all(|file| file["path"] != "src/untracked.rs")
    );

    let root = Command::new("git")
        .arg("-C")
        .arg(repo.path())
        .args(["rev-list", "--max-parents=0", "HEAD"])
        .output()
        .unwrap();
    assert!(root.status.success());
    let root = String::from_utf8(root.stdout).unwrap();
    let root_output = revision(root.trim())
        .current_dir(repo.path().join("src"))
        .args(["--format", "json", "--self-contained"])
        .output()
        .unwrap();
    assert!(
        root_output.status.success(),
        "{}",
        String::from_utf8_lossy(&root_output.stderr)
    );
    let root_value: serde_json::Value = serde_json::from_slice(&root_output.stdout).unwrap();
    assert!(
        root_value["snapshots"]["old"]["files"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    let root_files = root_value["snapshots"]["new"]["files"].as_array().unwrap();
    let root_parser = root_files
        .iter()
        .find(|file| file["path"] == "src/parser.rs")
        .unwrap();
    assert!(
        root_parser["text"].as_str().unwrap().contains('1'),
        "{root_parser}"
    );
}

#[test]
fn repository_flag_selects_vcs_from_outside_tree() {
    let repo = tempdir().unwrap();
    let outside = tempdir().unwrap();
    let run = init(repo.path());
    write(repo.path(), "src/a.rs", "fn a() -> u64 { 1 }\n");
    run(&["add", "."]);
    run(&["commit", "-q", "-m", "first"]);
    write(repo.path(), "src/a.rs", "fn a() -> u64 { 2 }\n");
    run(&["add", "."]);
    run(&["commit", "-q", "-m", "second"]);

    let output = from_to("HEAD~1", "HEAD")
        .arg("-R")
        .arg(repo.path())
        .current_dir(outside.path())
        .args(["--format", "json", "--self-contained"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let old = value["snapshots"]["old"]["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|file| file["path"] == "src/a.rs")
        .unwrap();
    assert!(old["text"].as_str().unwrap().contains('1'), "{old}");
    let new = value["snapshots"]["new"]["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|file| file["path"] == "src/a.rs")
        .unwrap();
    assert!(new["text"].as_str().unwrap().contains('2'), "{new}");

    let revision = revision("HEAD")
        .arg("-R")
        .arg(repo.path())
        .current_dir(outside.path())
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert!(
        revision.status.success(),
        "{}",
        String::from_utf8_lossy(&revision.stderr)
    );
    let revision_value: serde_json::Value = serde_json::from_slice(&revision.stdout).unwrap();
    assert!(
        revision_value["snapshots"]["new"]["files"]
            .as_array()
            .unwrap()
            .iter()
            .any(|file| file["path"] == "src/a.rs")
    );
}

#[test]
fn mixed_endpoints_prefer_existing_paths_relative_to_caller() {
    let repo = tempdir().unwrap();
    let outside = tempdir().unwrap();
    let git = init(repo.path());
    write(repo.path(), "src/a.rs", "fn stored() {}\n");
    git(&["add", "."]);
    git(&["commit", "-qm", "stored"]);
    write(outside.path(), "HEAD/src/a.rs", "fn live() {}\n");
    let output = from_to("HEAD^{commit}", "HEAD")
        .current_dir(outside.path())
        .arg("--repo")
        .arg(repo.path().join("src"))
        .args(["--format", "json", "--self-contained"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(
        value["metadata"]["old"]
            .as_str()
            .unwrap()
            .starts_with("git:")
    );
    assert_eq!(value["metadata"]["new"], "directory:HEAD");
    assert_eq!(
        value["snapshots"]["new"]["files"][0]["text"],
        "fn live() {}\n"
    );
    assert_eq!(
        value["snapshots"]["old"]["files"][0]["text"],
        "fn stored() {}\n"
    );
}

#[test]
fn merges_require_two_explicit_endpoints() {
    let repo = tempdir().unwrap();
    let git = init(repo.path());
    git(&["commit", "--allow-empty", "-qm", "empty"]);
    git(&["checkout", "-qb", "side"]);
    write(repo.path(), "branch.rs", "fn branch() {}");
    git(&["add", "."]);
    git(&["commit", "-qm", "feature"]);
    git(&["checkout", "-q", "-"]);
    git(&["merge", "--no-ff", "-qm", "merge", "side"]);
    let output = revision("HEAD").current_dir(repo.path()).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("merge revision"));
    assert!(
        from_to("HEAD^1", "HEAD")
            .current_dir(repo.path())
            .output()
            .unwrap()
            .status
            .success()
    );
}

#[cfg(unix)]
#[test]
fn git_preserves_links_executability_and_binary_payloads() {
    use std::{
        fs,
        os::unix::fs::{PermissionsExt, symlink},
    };
    let repo = tempdir().unwrap();
    let git = init(repo.path());
    git(&["config", "core.filemode", "true"]);
    fs::write(repo.path().join("a"), [0, 255]).unwrap();
    fs::set_permissions(repo.path().join("a"), fs::Permissions::from_mode(0o755)).unwrap();
    symlink("a", repo.path().join("b")).unwrap();
    git(&["add", "."]);
    git(&["commit", "-qm", "modes"]);
    let output = revision("HEAD")
        .current_dir(repo.path())
        .args(["--format", "json", "--self-contained"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let files = &value["snapshots"]["new"]["files"];
    assert_eq!(files[0]["executable"], true);
    assert_eq!(files[0]["bytes"], serde_json::json!([0, 255]));
    assert_eq!(files[1]["kind"], "symlink");
    assert_eq!(files[1]["bytes"], serde_json::json!([97]));
}
