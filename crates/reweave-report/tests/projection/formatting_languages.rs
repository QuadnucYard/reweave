//! Per-language boundary suppression and intraline highlighting checks.

use super::*;

#[test]
fn python_brace_and_comma_changes_stay_visible_in_containers_and_intraline() {
    let old = "class Bag:\n    items = {1, 2}\n";
    let new = "class Bag:\n    items = 1\n";
    let diff = run(&[("src/bag.py", old)], &[("src/bag.py", new)]);
    let colored = terminal(
        &diff,
        &TerminalOptions {
            view: View::Hunks,
            color: true,
            ..Default::default()
        },
    );
    // The deleted `{` and `}` must retain underline emphasis (SGR 4) because
    // Python does not declare brace tokens as intraline noise.
    assert!(colored.contains("\x1b[4"), "{colored:?}");
    assert!(colored.contains('{') && colored.contains('}'), "{colored}");

    let old_file = "items = {1}\n";
    let new_file = "items = 1\n";
    let diff_file = run(&[("src/bag.py", old_file)], &[("src/bag.py", new_file)]);
    let plain = terminal(&diff_file, &TerminalOptions::default());
    assert!(
        plain.contains("-items = {1}") && plain.contains("+items = 1"),
        "{plain}"
    );
}
