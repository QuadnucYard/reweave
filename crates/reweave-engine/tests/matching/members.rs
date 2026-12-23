//! Review members across snapshots.

use super::*;

#[test]
fn visibility_only_field_change_keeps_member_continuation() {
    let diff = run(
        &[(
            "src/a.rs",
            "pub struct S {\n    pub(crate) field: u32,\n}\n",
        )],
        &[("src/a.rs", "pub struct S {\n    pub field: u32,\n}\n")],
    );
    let entry = match_for(&diff, "field");
    let change = change(&diff, "field");
    assert!(!change.properties.added, "{change:#?}");
    assert!(!change.properties.deleted, "{change:#?}");
    assert!(change.properties.modified, "{change:#?}");
    let edits = edits_text(&diff, entry.id);
    assert!(
        edits.iter().any(|line| line.contains("pub(crate) field")),
        "{edits:?}"
    );
    assert!(
        edits.iter().any(|line| line.contains("+    pub field")),
        "{edits:?}"
    );
    assert!(
        diff.changes
            .iter()
            .all(|change| !(change.properties.added || change.properties.deleted)),
        "{:#?}",
        diff.changes
    );
}

#[test]
fn member_extracted_to_another_struct_is_relocated() {
    let diff = run(
        &[(
            "src/a.rs",
            "pub struct Alpha {\n    pub association_applies: Option<bool>,\n    pub first: u32,\n}\n",
        )],
        &[(
            "src/a.rs",
            "pub struct Alpha {\n    pub first: u32,\n}\n\npub struct Beta {\n    pub association_applies: Option<bool>,\n    pub extra: u32,\n}\n",
        )],
    );
    let change = change(&diff, "association_applies");
    assert!(change.properties.relocated, "{change:#?}");
    assert!(change.properties.reparented, "{change:#?}");
    assert!(!change.properties.added, "{change:#?}");
    assert!(!change.properties.deleted, "{change:#?}");
    let new_id = change.new.expect("matched new member");
    let new_parent = diff.new.parent(new_id).expect("new member parent");
    assert_eq!(diff.new.entity_name(new_parent), Some("Beta"));
}
