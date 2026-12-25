# Review a change

[Product specification](../README.md#product-specification) · [Requirements](overview.md#requirement-index)

```sh
reweave inspect src/parser.rs
reweave diff -f '@-' -t '@' --view hunks --explain-matches
reweave diff -f before -t after --comment-loss --relocations
```

Use [inspection and diff options](cli.md#review-and-inspection) with files, directories or Git and JJ revisions. The library also accepts in-memory snapshots. No rename history is required. For changes projected onto a third tree, see [transport](transport.md).

## Inputs and scope

A single file is a tree with one entry. Distinguish absence from an empty file and preserve executable mode, entry kind, literal link target and exact bytes. Identify excluded or unavailable inputs and changes during capture. Reject a comparison that requires unavailable bytes. Treat malformed, oversized and unsupported source as inspectable bytes with explicit limits on structural analysis.

For supported languages (Rust, JavaScript/JSX, TypeScript/TSX, Python and Typst), expose declarations and nested members with their parents, owner hints, roles, headers, bodies, core and full ranges. Show where each fragment and child occurs. The full inventory and original bytes must be recoverable even on invalid syntax. Keep attached wrappers such as Python decorators, JS/TS `export` and `declare` statements, and Typst `#` code prefixes within each entity's full span while preserving the inner declaration kind. Distinguish structural indentation from changes inside multiline strings, template literals and raw blocks.

## Identity and uncertainty

Search across the entire selected scope, including unchanged files and existing destinations. Show competing candidates and evidence for and against a match. A shared name or position alone cannot prove identity. Leave indistinguishable twins ambiguous. Report tentative matches in ordinary review. Strict review, extraction and transport use only strong or explicitly confirmed continuations and retain unresolved alternatives.

## Movement and edits

- Report changes of name, path, parent, owner, relative order and local content independently. A line number shift alone has no effect. A method edited inside a moved parent has an inherited move and its own edit.
- Count a moved parent once. In a complete file rename, its children inherit that location change. A member that leaves its parent still has an independent move. Keep surviving children visible when their wrapper disappears.
- For reorder, compare the relative order of continuing siblings. Show both sequences when several minimal descriptions fit. Changing `A B C D E` to `B C A E D` requires two repositionings.
- Show splits and consolidations with supported source and destination groups, retained portions, counts, fractions and uncertainty. A retained original plus a copy produces an addition with a possible-copy annotation. Avoid inferring a split from a single weak match.
- Keep all edits available, including comments, imports, attributes, assertions, wrappers, separators, residual code and metadata. Account for each side’s source exactly once. Filters affect presentation only. A path filter accepts either endpoint of a move.

## Review presentation

Group the review by source, destination or container using existing placement facts. Keep unmatched wrapper fragments and residual paths discoverable. Suppress visually empty sections while retaining a summary of omitted boundary-only or whitespace-only edits, and a path to the file view. A clean entity list cannot imply identical inventories.

### Entity, hunk and file views

- Number visible top-level sections `[i/N]`. Include category, old/new names and paths, owner transition, relative order, inherited movement, exact local modification and uncertainty. Show attached docs before the header and header before the body. A moved parent's unchanged children need no repeated full hunks.
- Keep child placeholders in unmatched containers. Do not display a surviving method as deleted with its old wrapper. Avoid noise from structural punctuation and redundant field separators while retaining meaningful delimiters and exact edits.
- Group changed imports into one numbered `imports` section per file. Nest numbered `[source i/N]` subsections by the first import segment. Keep each source's edits together. A deleted source label uses header styling. Only changed lines receive deletion styling.
- Hunk view uses `---`, `+++`, original path pairs, `@@` ranges, side-specific line numbers and labels `added`, `deleted`, `modified` or `indentation`. Include paths for one-sided changes. Identify moved item hunks as local review material. File view compares complete file bytes under the recorded file pairing, uses `/dev/null` for missing sides and shows unchanged file renames, metadata-only changes and binary summaries.
- Show three context lines by default. Dim context and skipped spans. Use bold labels and token-level underlining without backgrounds for paired replacements. Keep identifiers and numbers intact. For `f(1)` becoming `f(1, 2)` underline just `, 2`. Use safe text boundaries and whole-line emphasis when intraline work exceeds its budget.
- Display leading-indentation-only changes once with `~` and the new line number, even in mixed content hunks. Never treat string, macro or comment content as cosmetic indentation. Preserve both old and new bytes in machine output.
- The relocation map groups by destination module then source module, listing names, changed owners and inherited motion. Distinguish explicit movement counts from inherited locations and explanatory splits.
- For statistics, count exact deleted and inserted bytes and unique touched physical lines per side per path. A changed part of a shared line counts once. Show indentation-only lines separately from `+/-`. Report structural counts, uncertainty, fallbacks and entry changes. Label the raw file pairing policy separately from entity-aligned comparisons.

### Comment comparison

Collect full line (`//`, `#`) and block comments including function interiors. Merge consecutive standalone line comments of the same style. Keep doc paragraphs together over blank lines when no intervening code exists. Keep trailing comments and comments belonging to different items distinguishable. For content comparison, ignore leading indentation and comment markers while retaining the text. Count each occurrence once across the two repositories, including repeated groups.

Print removed groups first and added groups second, with full text, path, line, doc or ordinary kind, enclosing item head and whether the item continues, was removed or is new. A partially shortened doc shows both full versions. Moving, reindenting or changing `///` to `//!` alone need not count as comment-content loss. Exact source and changed attachment remain separate verified facts. Report a change of owner or attachment independently, even if the same text occurs equally often in both trees. Normalized equality cannot authorize restoring, relocating or deleting a comment.

A partial loss and a changed attachment require different evidence. See [F17](scenarios.md#f17) and [selective recovery](editing.md#restore-selected-losses).
