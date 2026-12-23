//! Locate declaration boundaries, attachments and associated items.

use tree_sitter::Node;

use crate::LanguageProfile;

/// Associated type aliases and associated constants inside `impl`/`trait`
/// bodies are members of their container, not repository-global declarations.
/// Two unrelated impls can otherwise expose identical `type Item = ...` items.
pub(super) fn is_associated_item(node: Node<'_>) -> bool {
    if !matches!(node.kind(), "type_item" | "associated_type" | "const_item") {
        return false;
    }
    let Some(list) = node.parent() else {
        return false;
    };
    if list.kind() != "declaration_list" {
        return false;
    }
    matches!(
        list.parent().map(|parent| parent.kind()),
        Some("impl_item" | "trait_item")
    )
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
    let mut start = node.start_byte() as u64;
    let mut end = node.end_byte() as u64;
    let core_start = node.start_byte();

    let mut current = node;
    while let Some(previous) = current.prev_sibling() {
        if !is_preceding_attachment(previous, bytes, profile) {
            break;
        }
        if !bytes[previous.end_byte()..current.start_byte()]
            .iter()
            .all(u8::is_ascii_whitespace)
        {
            break;
        }
        start = previous.start_byte() as u64;
        current = previous;
    }
    debug_assert!(start <= core_start as u64);

    if profile.trailing_same_line_comment
        && let Some(next) = node.next_sibling()
        && next.kind().contains("comment")
    {
        let gap = &bytes[node.end_byte()..next.start_byte()];
        if gap.iter().all(|byte| matches!(byte, b' ' | b'\t' | b'\r')) {
            end = next.end_byte() as u64;
        }
    }
    (start, end)
}

fn is_preceding_attachment(node: Node<'_>, bytes: &[u8], profile: &LanguageProfile) -> bool {
    if profile
        .preceding_attachments
        .iter()
        .any(|kind| kind == node.kind())
    {
        return true;
    }
    profile.preceding_doc_comments && is_doc_comment(node, bytes)
}

fn is_doc_comment(node: Node<'_>, bytes: &[u8]) -> bool {
    if !node.kind().contains("comment") {
        return false;
    }
    let text = &bytes[node.byte_range()];
    (text.starts_with(b"///") && !text.starts_with(b"////"))
        || (text.starts_with(b"/**") && !text.starts_with(b"/***"))
}
