//! Check the public executable and its process-level interface.

use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_reweave"))
        .args(args)
        .output()
        .expect("run the reweave binary")
}

#[test]
fn version_reports_the_workspace_release() {
    let output = run(&["--version"]);
    assert!(output.status.success());
    assert_eq!(
        output.stdout,
        concat!("reweave ", env!("CARGO_PKG_VERSION"), "\n").as_bytes()
    );
    assert!(output.stderr.is_empty());
}

#[test]
fn help_goes_to_stdout() {
    let output = run(&["--help"]);
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("Usage: reweave"));
    assert!(output.stderr.is_empty());
}

#[test]
fn invalid_invocations_report_an_error_on_stderr() {
    for args in [&[][..], &["--unknown-option"]] {
        let output = run(args);
        assert_eq!(output.status.code(), Some(1), "{args:?}");
        assert!(output.stdout.is_empty());
        assert!(!output.stderr.is_empty());
    }
}
