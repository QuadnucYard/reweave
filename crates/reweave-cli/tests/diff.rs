//! End-to-end terminal reviews and process exit codes.

#[path = "diff/git.rs"]
mod git;
#[path = "diff/jj.rs"]
mod jj;
#[path = "diff/json.rs"]
mod json;

use std::{ffi::OsStr, path::Path, process::Command};

use tempfile::tempdir;

fn from_to(from: impl AsRef<OsStr>, to: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_reweave"));
    command.arg("diff").arg("-f").arg(from).arg("-t").arg(to);
    command
}

fn revision(selector: &str) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_reweave"));
    command.args(["diff", "-r", selector]);
    command
}

fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(path, text).unwrap();
}

#[test]
fn exit_code_reflects_differences() {
    let old = tempdir().unwrap();
    let new = tempdir().unwrap();
    write(old.path(), "a.rs", "fn a() {}\n");
    write(new.path(), "a.rs", "fn a() { }\n");

    let different = from_to(old.path(), new.path())
        .arg("--exit-code")
        .output()
        .unwrap();
    assert_eq!(different.status.code(), Some(1));

    let identical = from_to(old.path(), old.path())
        .arg("--exit-code")
        .output()
        .unwrap();
    assert_eq!(identical.status.code(), Some(0));
}

#[test]
fn color_and_pager_flags_control_output() {
    let old = tempdir().unwrap();
    let new = tempdir().unwrap();
    write(old.path(), "a.rs", "fn f() { 1 }\n");
    write(new.path(), "a.rs", "fn f() { 2 }\n");

    let colored = from_to(old.path(), new.path())
        .args(["--color", "always", "--pager", "never"])
        .output()
        .unwrap();
    assert!(colored.status.success());
    assert!(String::from_utf8_lossy(&colored.stdout).contains('\x1b'));

    let plain = from_to(old.path(), new.path())
        .args(["--color", "never", "--pager", "never"])
        .output()
        .unwrap();
    assert!(!String::from_utf8_lossy(&plain.stdout).contains('\x1b'));

    let paged = from_to(old.path(), new.path())
        .args(["--color", "never", "--pager", "always"])
        .env("PAGER", "cat")
        .output()
        .unwrap();
    assert!(paged.status.success());
    assert!(String::from_utf8_lossy(&paged.stdout).contains("fn f"));
}

#[test]
fn exclude_pure_moves_filters_unchanged_relocations() {
    let old = tempdir().unwrap();
    let new = tempdir().unwrap();
    write(
        old.path(),
        "src/a.rs",
        "fn just_moved() { helper(); }\nfn edited() -> u64 {\n    let a = 1;\n    let b = 2;\n    a + b\n}\n",
    );
    write(
        new.path(),
        "src/a.rs",
        "fn edited() -> u64 {\n    let a = 9;\n    let b = 2;\n    a + b\n}\n",
    );
    write(new.path(), "src/b.rs", "fn just_moved() { helper(); }\n");

    let output = from_to(old.path(), new.path())
        .args(["--exclude-pure-moves"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(!text.contains("just_moved"), "{text}");
    assert!(text.contains("edited"), "{text}");
    assert!(
        text.contains("filtered: 1 content-unchanged move"),
        "{text}"
    );
}

#[test]
fn p01_empty_entries_and_invocation_failures_use_the_selected_status_contract() {
    let old = tempdir().unwrap();
    let new = tempdir().unwrap();
    write(new.path(), "empty", "");
    let run = |a: &Path, b: &Path, flags: &[&str]| {
        from_to(a, b).args(flags).output().unwrap().status.code()
    };
    assert_eq!(run(old.path(), new.path(), &["--exit-code"]), Some(1));
    assert_eq!(
        run(old.path(), new.path(), &["--exit-code", "--no-verify"]),
        Some(2)
    );
    assert_eq!(run(old.path(), new.path(), &["--unknown"]), Some(1));
    assert_eq!(
        run(old.path(), new.path(), &["--unknown", "--exit-code"]),
        Some(2)
    );
}

#[test]
fn p07_either_path_selects_a_move_and_only_its_own_edits() {
    let old = tempdir().unwrap();
    let new = tempdir().unwrap();
    write(old.path(), "a.rs", "fn follows() {}\n");
    write(new.path(), "b.rs", "fn follows() {}\n");
    write(new.path(), "c.rs", "fn unrelated() {}\n");
    for path in ["a.rs", "b.rs"] {
        let output = from_to(old.path(), new.path())
            .args(["--path", path])
            .output()
            .unwrap();
        let text = String::from_utf8(output.stdout).unwrap();
        assert!(
            text.contains("a.rs -> b.rs") && !text.contains("unrelated"),
            "{text}"
        );
    }
}

#[test]
#[cfg(unix)]
fn p01_mode_only_change_is_visible() {
    use std::{fs, os::unix::fs::PermissionsExt};
    let a = tempdir().unwrap();
    let b = tempdir().unwrap();
    write(a.path(), "script", "");
    write(b.path(), "script", "");
    fs::set_permissions(b.path().join("script"), fs::Permissions::from_mode(0o755)).unwrap();
    let result = from_to(a.path(), b.path())
        .args(["--view", "files", "--exit-code"])
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(1));
    assert!(
        String::from_utf8(result.stdout)
            .unwrap()
            .contains("executable")
    );
}

#[test]
fn unchecked_reviews_and_filtered_diagnostics_are_explicit() {
    let old = tempdir().unwrap();
    let new = tempdir().unwrap();
    write(old.path(), "visible.rs", "fn f() {}\n");
    write(new.path(), "hidden.rs", "fn malformed( {\n");
    let output = from_to(old.path(), new.path())
        .args(["--path", "visible.rs", "--no-verify"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(
        text.contains("unchecked") && !text.contains("hidden.rs"),
        "{text}"
    );
    let json = from_to(old.path(), new.path())
        .args(["--format", "json"])
        .output()
        .unwrap();
    let value: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
    assert!(
        value["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["file"] == 0 && d["side"] == "new")
    );
}
