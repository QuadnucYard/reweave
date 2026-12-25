//! Compare complete comment groups by content and attachment.

mod groups;

use anstyle::Style;
use groups::collect_comments;
use reweave_model::{EntityId, SourcePart, TokenClass};

use super::*;

#[derive(Debug)]
struct CommentRecord {
    language: Box<str>,
    file: String,
    line: usize,
    context: Option<String>,
    item_head: Option<String>,
    item_status: Option<&'static str>,
    doc: bool,
    text: String,
    key: String,
    owner: EntityId,
    attachment: Attachment,
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Clone, Copy)]
enum Attachment {
    Outer,
    Inner,
    Body,
    Trailing,
}

pub(super) fn write_comment_losses(
    out: &mut String,
    diff: &RepositoryDiff,
    options: &TerminalOptions,
) {
    let mut pairs: BTreeMap<_, _> = diff.matches.iter().map(|m| (m.old, m.new)).collect();
    for (&a, &b) in &diff.root_matches {
        pairs.insert(diff.old.root(a), diff.new.root(b));
    }
    let old = collect_comments(&diff.old, &pairs.keys().copied().collect(), true);
    let new = collect_comments(&diff.new, &pairs.values().copied().collect(), false);

    // Consume continuing owners first so a surviving duplicate cannot mask
    // a removal elsewhere. Only then pair leftovers by normalized text.
    let mut by_owner = BTreeMap::new();
    for (i, c) in new.iter().enumerate().rev() {
        by_owner
            .entry((&c.key, c.owner, c.attachment))
            .or_insert_with(Vec::new)
            .push(i);
    }
    let mut used = vec![false; new.len()];
    let mut unmatched = Vec::new();
    for c in &old {
        if let Some(&owner) = pairs.get(&c.owner)
            && let Some(i) = by_owner
                .get_mut(&(&c.key, owner, c.attachment))
                .and_then(Vec::pop)
        {
            used[i] = true;
        } else {
            unmatched.push(c);
        }
    }
    let mut by_key = BTreeMap::new();
    for (i, c) in new.iter().enumerate().rev() {
        if !used[i] {
            by_key
                .entry((&c.language, &c.key))
                .or_insert_with(Vec::new)
                .push(i);
        }
    }
    let mut removed = Vec::new();
    let mut changed = Vec::new();
    for c in unmatched {
        if let Some(i) = by_key.get_mut(&(&c.language, &c.key)).and_then(Vec::pop) {
            used[i] = true;
            if options.visible(Some(&c.file), Some(&new[i].file)) {
                changed.push((c, &new[i]));
            }
        } else if options.visible(
            Some(&c.file),
            pairs
                .get(&c.owner)
                .map(|&id| diff.new.file(diff.new.file_of(id)).path.as_str()),
        ) {
            removed.push(c);
        }
    }
    let reverse: BTreeMap<_, _> = pairs.iter().map(|(&a, &b)| (b, a)).collect();
    let added: Vec<_> = new
        .iter()
        .enumerate()
        .filter_map(|(i, c)| {
            (!used[i]
                && options.visible(
                    reverse
                        .get(&c.owner)
                        .map(|&id| diff.old.file(diff.old.file_of(id)).path.as_str()),
                    Some(&c.file),
                ))
            .then_some(c)
        })
        .collect();
    if removed.is_empty() && added.is_empty() {
        let _ = writeln!(
            out,
            "\ncomment diff: {}",
            colored(style::added(), "none", options.color)
        );
    } else {
        let _ = writeln!(
            out,
            "\ncomment diff: {} {}",
            colored(
                style::deleted(),
                format!("-{}", removed.len()),
                options.color
            ),
            colored(style::added(), format!("+{}", added.len()), options.color)
        );
        for c in removed {
            write_comment_record(out, '-', style::deleted(), c, options.color);
        }
        for c in added {
            write_comment_record(out, '+', style::added(), c, options.color);
        }
    }
    for (before, after) in changed {
        let _ = writeln!(out, "  changed comment attachment");
        write_comment_record(out, '<', style::label(), before, options.color);
        write_comment_record(out, '>', style::label(), after, options.color);
    }
}

fn write_comment_record(
    out: &mut String,
    marker: char,
    marker_style: Style,
    comment: &CommentRecord,
    color: bool,
) {
    let kind = if comment.doc { "doc" } else { "comment" };
    let context = comment
        .context
        .as_deref()
        .map(|context| format!("  {context}"))
        .unwrap_or_default();
    let status = comment
        .item_status
        .map(|status| format!("  [{status}]"))
        .unwrap_or_default();
    let _ = writeln!(
        out,
        "  {}",
        colored(
            marker_style,
            format!(
                "{marker} {}:{}  {kind}{context}{status}",
                comment.file, comment.line
            ),
            color
        )
    );
    let head = comment.item_head.as_deref().unwrap_or("<file root>");
    let _ = writeln!(out, "    item: {head}");
    for line in comment.text.lines() {
        let _ = writeln!(out, "    | {line}");
    }
}
