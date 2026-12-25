//! Classify leaves and retain complete comment ranges using profile rules.

use reweave_model::{ByteRange, Token, TokenClass};
use tree_sitter::Node;

use crate::LanguageProfile;

pub(super) fn collect_tokens(
    root: Node<'_>,
    bytes: &[u8],
    profile: &LanguageProfile,
    out: &mut Vec<Token>,
) {
    let mut stack = vec![(root, false)];
    while let Some((node, in_macro)) = stack.pop() {
        let kind = node.kind();
        let in_macro = in_macro || profile.macro_kinds.iter().any(|k| k == kind);
        if profile.ignored_node_kinds.iter().any(|k| k == kind) {
            continue;
        }
        if profile.comment_kinds.iter().any(|k| k == kind) {
            let range = ByteRange::from(node.byte_range());
            if !range.is_empty() {
                out.push(Token {
                    range,
                    class: TokenClass::Comment,
                });
            }
            continue;
        }
        // Emit configured multiline literal spans atomically so leading
        // indentation inside them stays protected even when escapes or
        // fragments create child nodes.
        if profile.atomic_literal_kinds.iter().any(|k| k == kind) {
            let range = ByteRange::from(node.byte_range());
            if !range.is_empty() {
                out.push(Token {
                    range,
                    class: TokenClass::Literal,
                });
            }
            continue;
        }
        if node.child_count() == 0 {
            let range = ByteRange::from(node.byte_range());
            if !range.is_empty() {
                out.push(Token {
                    range,
                    class: classify_token(node, bytes, profile),
                });
            }
            continue;
        }
        // Gaps between children are absent from the leaf stream. Inside a
        // macro their whitespace can belong to an embedded language.
        let mut right = node.end_byte();
        for index in (0..node.child_count()).rev() {
            if let Some(child) = node.child(index) {
                if in_macro && child.end_byte() < right {
                    out.push(Token {
                        range: ByteRange::from(child.end_byte()..right),
                        class: TokenClass::MacroWhitespace,
                    });
                }
                right = child.start_byte();
                stack.push((child, in_macro));
            }
        }
    }
}

fn classify_token(node: Node<'_>, bytes: &[u8], profile: &LanguageProfile) -> TokenClass {
    let kind = node.kind();
    if profile.comment_kinds.iter().any(|k| k == kind) {
        return TokenClass::Comment;
    }
    if profile.identifier_kinds.iter().any(|k| k == kind) {
        return TokenClass::Identifier;
    }
    if profile.literal_kinds.iter().any(|k| k == kind) {
        return TokenClass::Literal;
    }
    if !node.is_named() {
        let text = &bytes[node.byte_range()];
        if !text.is_empty() && text.iter().all(u8::is_ascii_alphabetic) {
            return TokenClass::Keyword;
        }
        return TokenClass::Punct;
    }
    TokenClass::Other
}
