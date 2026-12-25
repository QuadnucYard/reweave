//! Align exact lines, guarding indentation inside protected tokens.

use imara_diff::{Algorithm, Diff, InternedInput, TokenSource};
use reweave_model::{
    ByteRange, FileId, Side, SourceEdit, SourceRef, SourceSpan, Token, TokenClass, indentation_only,
};

struct NormalizedLines<'a> {
    lines: Vec<&'a [u8]>,
}

impl<'a> TokenSource for NormalizedLines<'a> {
    type Token = &'a [u8];
    type Tokenizer = std::vec::IntoIter<&'a [u8]>;

    fn tokenize(&self) -> Self::Tokenizer {
        self.lines.clone().into_iter()
    }

    fn estimate_tokens(&self) -> u32 {
        self.lines.len() as u32
    }
}

fn alignment_lines<'a>(
    bytes: &'a [u8],
    starts: &[u64],
    lines: u32,
    significant_indentation: bool,
) -> Vec<&'a [u8]> {
    (0..lines)
        .map(|line| {
            let start = starts[line as usize] as usize;
            let end = line_end(starts, bytes.len() as u64, line + 1) as usize;
            let text = &bytes[start..end];
            if significant_indentation {
                return text;
            }
            let indent = text
                .iter()
                .position(|byte| !matches!(byte, b' ' | b'\t'))
                .unwrap_or(text.len());
            &text[indent..]
        })
        .collect()
}

struct SideCtx<'a> {
    side: Side,
    file: FileId,
    base: ByteRange,
    bytes: &'a [u8],
    starts: &'a [u64],
    tokens: &'a [Token],
}

impl SideCtx<'_> {
    fn raw_line(&self, line: u32) -> &[u8] {
        let start = self.starts[line as usize] as usize;
        let end = line_end(self.starts, self.bytes.len() as u64, line + 1) as usize;
        &self.bytes[start..end]
    }

    fn source_range(&self, line: u32) -> ByteRange {
        let start = self.starts[line as usize];
        let end = line_end(self.starts, self.bytes.len() as u64, line + 1);
        offset_range(self.base, start, end)
    }

    fn source_span(&self, line: u32) -> SourceSpan {
        SourceSpan::new(self.file, self.source_range(line))
    }

    fn protected(&self, line: u32) -> bool {
        leading_whitespace_is_protected(
            self.base,
            self.bytes,
            self.starts,
            line..line + 1,
            self.tokens,
        )
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "keep old and new span inputs explicit"
)]
pub(super) fn diff_spans(
    old_side: Side,
    old_file: FileId,
    old_range: ByteRange,
    old_bytes: &[u8],
    old_tokens: &[Token],
    new_side: Side,
    new_file: FileId,
    new_range: ByteRange,
    new_bytes: &[u8],
    new_tokens: &[Token],
    significant_indentation: bool,
) -> (Vec<SourceEdit>, bool) {
    if old_bytes == new_bytes {
        return (
            vec![SourceEdit::Equal {
                old: SourceRef::new(old_side, SourceSpan::new(old_file, old_range)),
                new: SourceRef::new(new_side, SourceSpan::new(new_file, new_range)),
            }],
            false,
        );
    }

    let (old_starts, old_lines) = line_index(old_bytes);
    let (new_starts, new_lines) = line_index(new_bytes);
    let old_ctx = SideCtx {
        side: old_side,
        file: old_file,
        base: old_range,
        bytes: old_bytes,
        starts: &old_starts,
        tokens: old_tokens,
    };
    let new_ctx = SideCtx {
        side: new_side,
        file: new_file,
        base: new_range,
        bytes: new_bytes,
        starts: &new_starts,
        tokens: new_tokens,
    };

    let input = InternedInput::new(
        NormalizedLines {
            lines: alignment_lines(old_bytes, &old_starts, old_lines, significant_indentation),
        },
        NormalizedLines {
            lines: alignment_lines(new_bytes, &new_starts, new_lines, significant_indentation),
        },
    );
    let mut diff = Diff::compute(Algorithm::Histogram, &input);
    diff.postprocess_lines(&input);

    let mut edits = Vec::new();
    let mut old_line = 0u32;
    let mut new_line = 0u32;

    for hunk in diff.hunks() {
        if hunk.before.start > old_line || hunk.after.start > new_line {
            emit_aligned_region(
                &mut edits,
                &old_ctx,
                &new_ctx,
                old_line,
                hunk.before.start - old_line,
                new_line,
                hunk.after.start - new_line,
                significant_indentation,
            );
        }
        if !hunk.before.is_empty() {
            let start = old_ctx.source_range(hunk.before.start);
            let end = old_ctx.source_range(hunk.before.end - 1);
            push_delete(
                &mut edits,
                SourceRef::new(
                    old_side,
                    SourceSpan::new(old_file, ByteRange::new(start.start, end.end)),
                ),
            );
        }
        if !hunk.after.is_empty() {
            let start = new_ctx.source_range(hunk.after.start);
            let end = new_ctx.source_range(hunk.after.end - 1);
            push_insert(
                &mut edits,
                SourceRef::new(
                    new_side,
                    SourceSpan::new(new_file, ByteRange::new(start.start, end.end)),
                ),
            );
        }
        old_line = hunk.before.end;
        new_line = hunk.after.end;
    }

    emit_aligned_region(
        &mut edits,
        &old_ctx,
        &new_ctx,
        old_line,
        old_lines.saturating_sub(old_line),
        new_line,
        new_lines.saturating_sub(new_line),
        significant_indentation,
    );
    (edits, true)
}

#[expect(
    clippy::too_many_arguments,
    reason = "keep region bounds and indentation policy explicit"
)]
fn emit_aligned_region(
    edits: &mut Vec<SourceEdit>,
    old: &SideCtx<'_>,
    new: &SideCtx<'_>,
    old_start: u32,
    old_count: u32,
    new_start: u32,
    new_count: u32,
    significant_indentation: bool,
) {
    let paired = old_count.min(new_count);
    for offset in 0..paired {
        let old_line = old_start + offset;
        let new_line = new_start + offset;
        let old_raw = old.raw_line(old_line);
        let new_raw = new.raw_line(new_line);
        if old_raw == new_raw {
            push_equal(
                edits,
                SourceRef::new(old.side, old.source_span(old_line)),
                SourceRef::new(new.side, new.source_span(new_line)),
            );
        } else if !significant_indentation
            && indentation_only(old_raw, new_raw)
            && !old.protected(old_line)
            && !new.protected(new_line)
        {
            push_indentation(
                edits,
                SourceRef::new(old.side, old.source_span(old_line)),
                SourceRef::new(new.side, new.source_span(new_line)),
            );
        } else {
            push_delete(edits, SourceRef::new(old.side, old.source_span(old_line)));
            push_insert(edits, SourceRef::new(new.side, new.source_span(new_line)));
        }
    }
    for offset in paired..old_count {
        let old_line = old_start + offset;
        push_delete(edits, SourceRef::new(old.side, old.source_span(old_line)));
    }
    for offset in paired..new_count {
        let new_line = new_start + offset;
        push_insert(edits, SourceRef::new(new.side, new.source_span(new_line)));
    }
}

fn push_equal(edits: &mut Vec<SourceEdit>, old: SourceRef, new: SourceRef) {
    if let Some(SourceEdit::Equal {
        old: previous_old,
        new: previous_new,
    }) = edits.last_mut()
        && merge_refs(previous_old, old)
        && merge_refs(previous_new, new)
    {
        return;
    }
    edits.push(SourceEdit::Equal { old, new });
}

fn push_indentation(edits: &mut Vec<SourceEdit>, old: SourceRef, new: SourceRef) {
    if let Some(SourceEdit::Indentation {
        old: previous_old,
        new: previous_new,
    }) = edits.last_mut()
        && merge_refs(previous_old, old)
        && merge_refs(previous_new, new)
    {
        return;
    }
    edits.push(SourceEdit::Indentation { old, new });
}

fn push_delete(edits: &mut Vec<SourceEdit>, old: SourceRef) {
    if let Some(SourceEdit::Delete { old: previous }) = edits.last_mut()
        && merge_refs(previous, old)
    {
        return;
    }
    edits.push(SourceEdit::Delete { old });
}

fn push_insert(edits: &mut Vec<SourceEdit>, new: SourceRef) {
    if let Some(SourceEdit::Insert { new: previous }) = edits.last_mut()
        && merge_refs(previous, new)
    {
        return;
    }
    edits.push(SourceEdit::Insert { new });
}

fn merge_refs(previous: &mut SourceRef, next: SourceRef) -> bool {
    if previous.span.file == next.span.file && previous.span.range.end == next.span.range.start {
        previous.span.range.end = next.span.range.end;
        true
    } else {
        false
    }
}

fn leading_whitespace_is_protected(
    base: ByteRange,
    bytes: &[u8],
    starts: &[u64],
    line_range: std::ops::Range<u32>,
    tokens: &[Token],
) -> bool {
    for line in line_range {
        let start = starts[line as usize];
        let whitespace = bytes[start as usize..]
            .iter()
            .take_while(|byte| matches!(byte, b' ' | b'\t'))
            .count();
        if whitespace == 0 {
            continue;
        }
        let absolute_start = base.start + start;
        let absolute_end = absolute_start + whitespace as u64;
        let first = tokens.partition_point(|token| token.range.end <= absolute_start);
        if tokens[first..]
            .iter()
            .take_while(|token| token.range.start < absolute_end)
            .any(|token| {
                matches!(
                    token.class,
                    TokenClass::Literal | TokenClass::Comment | TokenClass::MacroWhitespace
                )
            })
        {
            return true;
        }
    }
    false
}

fn offset_range(base: ByteRange, start: u64, end: u64) -> ByteRange {
    ByteRange::new(base.start + start, base.start + end)
}

fn line_index(bytes: &[u8]) -> (Vec<u64>, u32) {
    let mut starts = vec![0u64];
    for (index, byte) in bytes.iter().enumerate() {
        if *byte == b'\n' {
            starts.push(index as u64 + 1);
        }
    }
    let lines = if bytes.is_empty() {
        0
    } else if bytes.ends_with(b"\n") {
        starts.len() as u32 - 1
    } else {
        starts.len() as u32
    };
    (starts, lines)
}

fn line_end(starts: &[u64], total: u64, line: u32) -> u64 {
    starts.get(line as usize).copied().unwrap_or(total)
}
