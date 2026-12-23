//! Stored JJ reads must not change the working copy.

use super::*;

fn init(repo: &Path) -> Option<impl Fn(&[&str]) -> String + '_> {
    if Command::new("jj").arg("--version").output().is_err() {
        return None;
    }
    let config = tempdir().unwrap();
    std::fs::write(
        config.path().join("test.toml"),
        "[user]\nname='Test'\nemail='test@example.invalid'\n[signing]\nbehavior='drop'\n",
    )
    .unwrap();
    let run = move |args: &[&str]| {
        let result = Command::new("jj")
            .current_dir(repo)
            .env("JJ_CONFIG", config.path())
            .args(args)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "jj {args:?} failed: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        String::from_utf8(result.stdout).unwrap().trim().to_string()
    };
    run(&["git", "init", "--colocate"]);
    Some(run)
}

#[test]
fn jj_git_provider_reads_git_backed_revisions() {
    let repo = tempdir().unwrap();
    let Some(run) = init(repo.path()) else { return };
    write(repo.path(), "src/a.rs", "fn parser() -> u64 { 1 }\n");
    run(&["describe", "-m", "one"]);
    let old = run(&["log", "-r", "@", "--no-graph", "-T", "commit_id"]);
    run(&["new"]);
    write(repo.path(), "src/a.rs", "fn parser() -> u64 { 2 }\n");
    write(repo.path(), "src/b.rs", "fn moved() {}\n");
    run(&["describe", "-m", "two"]);
    let new = run(&["log", "-r", "@", "--no-graph", "-T", "commit_id"]);

    let output = from_to(&old, &new)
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
    let files = value["snapshots"]["new"]["files"].as_array().unwrap();
    let a = files
        .iter()
        .find(|file| file["path"] == "src/a.rs")
        .unwrap();
    assert!(a["text"].as_str().unwrap().contains("2"));
    assert!(files.iter().any(|file| file["path"] == "src/b.rs"));

    let revision_output = revision(&new)
        .current_dir(repo.path().join("src"))
        .args(["--format", "json", "--self-contained"])
        .output()
        .unwrap();
    assert!(
        revision_output.status.success(),
        "{}",
        String::from_utf8_lossy(&revision_output.stderr)
    );
    let revision_value: serde_json::Value =
        serde_json::from_slice(&revision_output.stdout).unwrap();
    let revision_old_files = revision_value["snapshots"]["old"]["files"]
        .as_array()
        .unwrap();
    assert!(
        revision_old_files
            .iter()
            .all(|file| file["path"] != "src/b.rs")
    );
    let revision_files = revision_value["snapshots"]["new"]["files"]
        .as_array()
        .unwrap();
    assert!(revision_files.iter().any(|file| file["path"] == "src/b.rs"));

    let outside = tempdir().unwrap();
    let repository_output = revision(&new)
        .arg("-R")
        .arg(repo.path())
        .current_dir(outside.path())
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert!(
        repository_output.status.success(),
        "{}",
        String::from_utf8_lossy(&repository_output.stderr)
    );
    let repository_value: serde_json::Value =
        serde_json::from_slice(&repository_output.stdout).unwrap();
    let repository_files = repository_value["snapshots"]["new"]["files"]
        .as_array()
        .unwrap();
    assert!(
        repository_files
            .iter()
            .any(|file| file["path"] == "src/b.rs")
    );
}

#[test]
fn stored_at_preserves_operation_and_live_edits() {
    let repo = tempdir().unwrap();
    let Some(run) = init(repo.path()) else { return };
    write(repo.path(), "a.rs", "fn stored() {}\n");
    #[cfg(unix)]
    {
        use std::{
            fs,
            os::unix::fs::{PermissionsExt, symlink},
        };
        fs::set_permissions(repo.path().join("a.rs"), fs::Permissions::from_mode(0o755)).unwrap();
        symlink("a.rs", repo.path().join("link\nname")).unwrap();
    }
    run(&["describe", "-m", "stored"]);
    write(repo.path(), "a.rs", "fn live() {}\n");
    let op = || {
        run(&[
            "--ignore-working-copy",
            "op",
            "log",
            "--limit",
            "1",
            "--no-graph",
            "-T",
            "id",
        ])
    };
    let before = op();
    let output = revision("@")
        .current_dir(repo.path())
        .args(["--format", "json", "--self-contained"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let label = value["metadata"]["new"].as_str().unwrap();
    assert!(
        label.starts_with("jj:") && label.ends_with(&before),
        "{label}"
    );
    let files = &value["snapshots"]["new"]["files"];
    assert_eq!(files[0]["text"], "fn stored() {}\n");
    #[cfg(unix)]
    {
        assert_eq!(files[0]["executable"], true);
        assert_eq!(files[1]["kind"], "symlink");
        assert_eq!(files[1]["path"], "link\nname");
        assert_eq!(files[1]["bytes"], serde_json::json!(b"a.rs"));
    }
    assert_eq!(op(), before);
    assert_eq!(
        std::fs::read_to_string(repo.path().join("a.rs")).unwrap(),
        "fn live() {}\n"
    );
}

#[test]
fn fallback_requires_unrecognized_syntax_and_a_unique_git_revision() {
    let repo = tempdir().unwrap();
    let Some(run) = init(repo.path()) else { return };
    write(repo.path(), "a.rs", "fn stored() {}\n");
    run(&["new"]);
    let output = revision("HEAD").current_dir(repo.path()).output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("Git fallback"));
    for (selector, reason) in [("@ | @-", "ambiguous"), ("none()", "empty")] {
        let output = from_to("HEAD", selector)
            .current_dir(repo.path())
            .output()
            .unwrap();
        assert!(!output.status.success());
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(
            error.contains(reason) && !error.contains("fallback"),
            "{error}"
        );
    }
}

#[test]
fn conflicts_are_never_materialized_as_regular_files() {
    let repo = tempdir().unwrap();
    let Some(run) = init(repo.path()) else { return };
    let id = || run(&["log", "-r", "@", "--no-graph", "-T", "commit_id"]);
    write(repo.path(), "a.rs", "fn base() {}\n");
    let base = id();
    run(&["new"]);
    write(repo.path(), "a.rs", "fn left() {}\n");
    let left = id();
    run(&["new", &base]);
    write(repo.path(), "a.rs", "fn right() {}\n");
    run(&["new", "@", &left]);
    let output = from_to("HEAD", "@")
        .current_dir(repo.path())
        .output()
        .unwrap();
    assert!(!output.status.success());
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(
        error.contains("conflicts") && !error.contains("fallback"),
        "{error}"
    );
}
