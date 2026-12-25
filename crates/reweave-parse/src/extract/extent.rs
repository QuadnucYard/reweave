//! Locate declaration boundaries, attachments and associated items.

use tree_sitter::Node;

use crate::LanguageProfile;

/// Nested declarations configured as parent-local members of their container.
pub(super) fn is_associated_item(node: Node<'_>, profile: &LanguageProfile) -> bool {
    let Some(list) = node.parent() else {
        return false;
    };
    let Some(container) = list.parent() else {
        return false;
    };
    profile.associated_items.iter().any(|rule| {
        rule.kinds.iter().any(|kind| kind == node.kind())
            && rule.parent == list.kind()
            && rule.containers.iter().any(|kind| kind == container.kind())
    })
}

/// Includes the line's leading spaces/tabs in an entity extent. Indentation
/// before a declaration belongs to that declaration, not to the enclosing
/// residual source; otherwise a reindent becomes nonlocal whitespace churn.
pub(super) fn line_indent_start(bytes: &[u8], start: u64) -> u64 {
    let start = start as usize;
    let line_start = bytes[..start]
        .iter()
        .rposition(|byte| *byte == b'\n')
        .map_or(0, |index| index + 1);
    if bytes[line_start..start]
        .iter()
        .all(|byte| matches!(byte, b' ' | b'\t'))
    {
        line_start as u64
    } else {
        start as u64
    }
}

pub(super) fn text_of(node: Node<'_>, bytes: &[u8]) -> String {
    String::from_utf8_lossy(&bytes[node.byte_range()]).into_owned()
}

pub(super) fn expanded_extent(
    node: Node<'_>,
    bytes: &[u8],
    profile: &LanguageProfile,
) -> (u64, u64) {
    let core_start = node.start_byte();
    let mut current = node;
    while let Some(parent) = current.parent() {
        if !is_wrapping_node(parent, current, profile) {
            break;
        }
        current = parent;
    }

    let mut start = current.start_byte() as u64;
    let mut end = current.end_byte() as u64;

    let mut cursor = current;
    while let Some(previous) = cursor.prev_sibling() {
        if !is_preceding_attachment(previous, bytes, profile) {
            break;
        }
        if !bytes[previous.end_byte()..cursor.start_byte()]
            .iter()
            .all(u8::is_ascii_whitespace)
        {
            break;
        }
        start = previous.start_byte() as u64;
        cursor = previous;
    }
    debug_assert!(start <= core_start as u64);

    if profile.trailing_same_line_comment
        && let Some(next) = current.next_sibling()
        && profile.comment_kinds.iter().any(|kind| kind == next.kind())
    {
        let gap = &bytes[current.end_byte()..next.start_byte()];
        if gap.iter().all(|byte| matches!(byte, b' ' | b'\t' | b'\r')) {
            end = next.end_byte() as u64;
        }
    }
    (start, end)
}

fn is_wrapping_node(parent: Node<'_>, child: Node<'_>, profile: &LanguageProfile) -> bool {
    profile.wrapper_rules.iter().any(|rule| {
        if rule.kind != parent.kind() {
            return false;
        }
        if rule
            .absent_fields
            .iter()
            .any(|field| parent.child_by_field_name(field).is_some())
        {
            return false;
        }
        if let Some(field) = &rule.field
            && parent.child_by_field_name(field) != Some(child)
        {
            return false;
        }
        !rule.single_named_child
            || (parent.named_child_count() == 1 && parent.named_child(0) == Some(child))
    })
}

fn is_preceding_attachment(node: Node<'_>, bytes: &[u8], profile: &LanguageProfile) -> bool {
    if profile
        .preceding_attachments
        .iter()
        .any(|kind| kind == node.kind())
    {
        return true;
    }
    profile.preceding_doc_comments && is_doc_comment(node, bytes, profile)
}

fn is_doc_comment(node: Node<'_>, bytes: &[u8], profile: &LanguageProfile) -> bool {
    if !profile.comment_kinds.iter().any(|kind| kind == node.kind()) {
        return false;
    }
    let text = &bytes[node.byte_range()];
    profile.file_syntax.comments.is_outer_doc(text)
}
