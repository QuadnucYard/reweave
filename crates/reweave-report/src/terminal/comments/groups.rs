//! Collect complete line and block comments with owner and attachment information.

use super::*;

pub(super) fn collect_comments(
    forest: &SourceForest,
    continuing: &BTreeSet<EntityId>,
    old: bool,
) -> Vec<CommentRecord> {
    let mut comments = Vec::new();
    for (index, source) in forest.files().iter().enumerate() {
        let file = FileId(index as u32);
        let bytes = &source.bytes;
        let starts = file_line_starts(forest, file);
        let mut groups: Vec<(EntityId, ByteRange)> = Vec::new();
        for token in forest
            .tokens(file)
            .iter()
            .filter(|t| t.class == TokenClass::Comment)
        {
            let range = token.range;
            let owner = owner_of(forest, file, range);
            if let Some((previous_owner, previous)) = groups.last_mut()
                && *previous_owner == owner
                && comments_merge(bytes, *previous, range)
            {
                previous.end = range.end;
            } else {
                groups.push((owner, range));
            }
        }
        for (owner, range) in groups {
            let (text, key, doc) = comment_parts(&bytes[range.as_usize()]);
            if key.is_empty() {
                continue;
            }
            let item = forest.entity(owner);
            let attached = !item.is_root();
            let label = item
                .name
                .as_deref()
                .or(item.owner.as_deref())
                .unwrap_or(&item.syntax_kind);
            let attachment = if text.starts_with("//!") || text.starts_with("/*!") {
                Attachment::Inner
            } else if range.end <= item.extent.core.start {
                Attachment::Outer
            } else if !standalone_line_comment(bytes, range) {
                Attachment::Trailing
            } else {
                Attachment::Body
            };
            comments.push(CommentRecord {
                file: source.path.to_string(),
                line: line_number(&starts, range.start) as usize,
                context: attached.then(|| format!("{} {label}", item.category.as_str())),
                item_head: attached.then(|| entity_head(forest, owner)),
                item_status: attached.then_some(if continuing.contains(&owner) {
                    "item continues"
                } else if old {
                    "item deleted"
                } else {
                    "item added"
                }),
                owner,
                attachment,
                text,
                key,
                doc,
            });
        }
    }
    comments
}

fn owner_of(forest: &SourceForest, file: FileId, range: ByteRange) -> EntityId {
    let mut id = forest.root(file);
    loop {
        let layout = &forest.entity(id).layout;
        let slot = layout.partition_point(|part| match part {
            SourcePart::Child(child) => forest.entity(*child).extent.full.end <= range.start,
            SourcePart::Fragment(part) => part.end <= range.start,
        });
        match layout.get(slot) {
            Some(SourcePart::Child(child))
                if forest.entity(*child).extent.full.contains_range(range) =>
            {
                id = *child
            }
            _ => return id,
        }
    }
}

fn comments_merge(bytes: &[u8], previous: ByteRange, current: ByteRange) -> bool {
    let previous_text = &bytes[previous.as_usize()];
    let current_text = &bytes[current.as_usize()];
    if !previous_text.starts_with(b"//") || !current_text.starts_with(b"//") {
        return false;
    }
    if !standalone_line_comment(bytes, previous) || !standalone_line_comment(bytes, current) {
        return false;
    }
    let gap = &bytes[previous.end as usize..current.start as usize];
    if !gap.iter().all(u8::is_ascii_whitespace) {
        return false;
    }
    let line_gap =
        gap.iter().filter(|&&b| b == b'\n').count() + usize::from(previous_text.ends_with(b"\n"));
    let previous_doc = is_doc_comment(previous_text);
    let current_doc = is_doc_comment(current_text);
    if previous_doc && current_doc {
        return line_gap >= 1;
    }
    previous_doc == current_doc && line_gap == 1
}

fn standalone_line_comment(bytes: &[u8], range: ByteRange) -> bool {
    let line_start = bytes[..range.start as usize]
        .iter()
        .rposition(|byte| *byte == b'\n')
        .map_or(0, |index| index + 1);
    bytes[line_start..range.start as usize]
        .iter()
        .all(u8::is_ascii_whitespace)
}

fn is_doc_comment(text: &[u8]) -> bool {
    let text = text.trim_ascii_start();
    text.starts_with(b"///") || text.starts_with(b"//!")
}

fn comment_parts(bytes: &[u8]) -> (String, String, bool) {
    let text = String::from_utf8_lossy(bytes)
        .lines()
        .map(str::trim)
        .collect::<Vec<_>>()
        .join("\n");
    let text = text.trim().to_string();
    let lines: Vec<&str> = text.lines().collect();
    let doc = lines
        .iter()
        .find(|line| !line.is_empty())
        .is_some_and(|line| {
            line.starts_with("///")
                || line.starts_with("//!")
                || line.starts_with("/**")
                || line.starts_with("/*!")
        });
    let key = if lines
        .iter()
        .all(|line| line.is_empty() || line.starts_with("//"))
    {
        lines
            .iter()
            .map(|line| strip_line_comment(line))
            .collect::<Vec<_>>()
            .join("\n")
    } else {
        strip_block_comment(&text).to_string()
    };
    (text, key.trim().to_string(), doc)
}

fn strip_line_comment(line: &str) -> &str {
    line.strip_prefix("///")
        .or_else(|| line.strip_prefix("//!"))
        .or_else(|| line.strip_prefix("//"))
        .unwrap_or(line)
        .trim()
}

fn strip_block_comment(text: &str) -> &str {
    let text = text
        .strip_prefix("/**")
        .or_else(|| text.strip_prefix("/*!"))
        .or_else(|| text.strip_prefix("/*"))
        .unwrap_or(text);
    text.strip_suffix("*/").unwrap_or(text).trim()
}

fn entity_head(forest: &SourceForest, entity_id: EntityId) -> String {
    let entity = forest.entity(entity_id);
    let range = entity.extent.header.unwrap_or(entity.extent.core);
    let bytes = &forest.file(forest.file_of(entity_id)).bytes;
    let text = String::from_utf8_lossy(&bytes[range.as_usize()]);
    let normalized = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if normalized.is_empty() {
        "<no header>".to_string()
    } else {
        normalized
    }
}
