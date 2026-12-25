//! Entry changes and unified file hunks using the engine's file pairing.

use imara_diff::{Algorithm, Diff, InternedInput};
use reweave_model::{SourceFile, SourceSpan};

use super::{hunks::render_lines, *};

#[derive(Default)]
struct Churn {
    inserted: usize,
    removed: usize,
    indentation: usize,
    inserted_bytes: usize,
    removed_bytes: usize,
}

pub(super) fn write_entries(
    out: &mut String,
    diff: &RepositoryDiff,
    caches: &Caches,
    options: &TerminalOptions,
) {
    let raw = options.view == View::Files;
    let paired: BTreeSet<_> = diff.root_matches.values().copied().collect();
    let old_ids = (0..diff.old.files().len()).map(|i| FileId(i as u32));
    let new_ids = (0..diff.new.files().len()).map(|i| FileId(i as u32));
    let entries = old_ids
        .map(|a| (Some(a), diff.root_matches.get(&a).copied()))
        .chain(
            new_ids
                .filter(|b| !paired.contains(b))
                .map(|b| (None, Some(b))),
        );
    let mut total = Churn::default();
    let mut indentation = BTreeMap::new();
    if raw {
        for edit in diff.comparisons.iter().flat_map(|c| &c.edits) {
            if let SourceEdit::Indentation { old, new } = edit {
                for (i, j) in
                    line_range(&caches.old, old.span).zip(line_range(&caches.new, new.span))
                {
                    indentation.insert((old.span.file, new.span.file, i), j);
                }
            }
        }
    }
    for (a, b) in entries {
        let old = a.map(|id| diff.old.file(id));
        let new = b.map(|id| diff.new.file(id));
        let from = old.map(|f| f.path.as_str());
        let to = new.map(|f| f.path.as_str());
        if old == new || !options.visible(from, to) {
            continue;
        }
        let left = from.unwrap_or("/dev/null");
        let right = to.unwrap_or("/dev/null");
        let metadata = old.map(mode) != new.map(mode);
        let equal = old.zip(new).is_some_and(|(x, y)| x.bytes == y.bytes);
        if equal && !metadata && options.exclude_pure_moves {
            continue;
        }
        if metadata {
            let _ = writeln!(
                out,
                "entry {left} ({}) -> {right} ({})",
                old.map_or("absent", mode),
                new.map_or("absent", mode)
            );
        }
        if equal {
            if left != right {
                let _ = writeln!(out, "file {left} -> {right} (content unchanged)");
            }
            continue;
        }
        if raw {
            let _ = writeln!(
                out,
                "{}\n{}",
                colored(style::bold(), format!("--- {left}"), options.color),
                colored(style::bold(), format!("+++ {right}"), options.color)
            );
        }
        let before = old.map_or(&[][..], |f| &f.bytes);
        let after = new.map_or(&[][..], |f| &f.bytes);
        if old.into_iter().chain(new).any(|f| !f.is_text()) {
            let _ = writeln!(
                out,
                "binary or link target {left} -> {right} ({} -> {} bytes)",
                before.len(),
                after.len()
            );
            total.removed_bytes += before.len();
            total.inserted_bytes += after.len();
        } else if raw {
            let indented = |i| {
                a.zip(b)
                    .and_then(|(x, y)| indentation.get(&(x, y, i)).copied())
            };
            let lines = compare_lines(before, after, indented, &mut total);
            let ignored_tokens = b
                .and_then(|file| diff.new.file_syntax(file))
                .or_else(|| a.and_then(|file| diff.old.file_syntax(file)))
                .map_or(&[][..], |syntax| &syntax.intraline_ignored_tokens);
            render_lines(out, &lines, options, ignored_tokens);
        }
    }
    if raw && options.stats {
        let _ = writeln!(
            out,
            "\nstatistics (raw files), recorded file pairs\n  +{} -{} lines, +{} -{} bytes\n  ~{} indentation-only lines (excluded from +/-)",
            total.inserted,
            total.removed,
            total.inserted_bytes,
            total.removed_bytes,
            total.indentation
        );
    }
}

fn mode(file: &SourceFile) -> &'static str {
    if file.executable {
        "executable"
    } else {
        file.kind.as_str()
    }
}

fn line_range(starts: &[Vec<u64>], span: SourceSpan) -> std::ops::RangeInclusive<u64> {
    let lines = &starts[span.file.0 as usize];
    line_number(lines, span.range.start)..=line_number(lines, span.range.end - 1)
}

fn compare_lines(
    before: &[u8],
    after: &[u8],
    indented: impl Fn(u64) -> Option<u64>,
    total: &mut Churn,
) -> Vec<Display> {
    let input = InternedInput::new(before, after);
    let mut diff = Diff::compute(Algorithm::Histogram, &input);
    diff.postprocess_lines(&input);
    let lines = |bytes: &[u8]| {
        bytes
            .split_inclusive(|b| *b == b'\n')
            .map(|b| String::from_utf8_lossy(b).into_owned())
            .collect::<Vec<_>>()
    };
    let old = lines(before);
    let new = lines(after);
    let mut output = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < old.len() || j < new.len() {
        let removed = i < old.len() && (j == new.len() || diff.is_removed(i as u32));
        let added = j < new.len() && (i == old.len() || diff.is_added(j as u32));
        let x = i as u64 + 1;
        let y = j as u64 + 1;
        let prefix = if removed
            && added
            && indented(x) == Some(y)
            && reweave_model::indentation_only(old[i].as_bytes(), new[j].as_bytes())
        {
            total.indentation += 1;
            total.removed_bytes += old[i].len();
            total.inserted_bytes += new[j].len();
            '~'
        } else if removed && !(added && indented(x).is_some_and(|n| n > y)) {
            total.removed += 1;
            total.removed_bytes += old[i].len();
            '-'
        } else if added {
            total.inserted += 1;
            total.inserted_bytes += new[j].len();
            '+'
        } else {
            ' '
        };
        let line = if prefix == '-' { &old[i] } else { &new[j] };
        let mut text = line.trim_end_matches(['\n', '\r']).to_string();
        if !line.ends_with('\n') {
            text.push_str("\n\\ No newline at end of file");
        }
        output.push(Display {
            prefix,
            text,
            old_number: (prefix != '+').then_some(x),
            new_number: (prefix != '-').then_some(y),
            old_count: u64::from(prefix != '+'),
            new_count: u64::from(prefix != '-'),
            changed: prefix != ' ',
        });
        i += usize::from(prefix != '+');
        j += usize::from(prefix != '-');
    }
    output
}
