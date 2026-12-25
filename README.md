# Reweave

Reweave follows declarations across files so you can review a refactor
and the edits inside each moved item together. It supports Rust,
JavaScript/JSX, TypeScript/TSX, Python and Typst out of the box. The
current CLI provides read-only `inspect` and two-tree `diff`. The
[design](docs/design/README.md) also describes planned editing, transport
and conflict recovery workflows.

## Try a review

Run the bundled parser reorganization from the workspace root.

```sh
example=crates/reweave-tests/fixtures/correspondence/parser_reorg
cargo run --locked -- diff -f "$example/old" -t "$example/new" \
  --relocations --comment-loss --stat
```

Look for the rename from `Parser` to `Cursor`, three methods moving out of
the original impl and the shortened documentation on `parse_expr`. The
relocation map groups destinations and distinguishes inherited moves from
independent ones. A possible copy is an addition with a link to a retained
original. Split and consolidation summaries reference the same matches.

## Compare your project

After `cargo build --locked --release`, use `target/release/reweave` or put
it on your path.

```sh
reweave inspect src/lib.rs --json
reweave diff -f ./before -t ./after --view hunks
reweave diff -r HEAD --view files --stat
reweave diff -R ../project -f HEAD~1 -t HEAD --path 'src/*.rs'
reweave diff -f '@-' -t '@' --explain-matches
reweave diff -f '@' -t . --scope review --exclude 'generated/*'
reweave diff -r '@' --format json --self-contained --pretty
```

- `inspect` reports paths, syntax, byte ranges, parent and child relationships,
  source ownership, diagnostics and reconstruction checks.
- `-f` and `-t` accept files, directories or revisions in any combination.
  Existing paths win and stay relative to your current directory. Use
  `-R PATH` to choose a repository for revision lookups. Use `-r REV` to
  compare a revision with its sole parent or an empty tree at a root.
  Supply both endpoints for a merge.
- Directory capture includes untracked files and skips VCS administration
  directories. `--scope review` also skips `target`, `node_modules`, `.venv`
  and `__pycache__`. Repeat `--exclude` for additional capture rules.
  Revision inputs always include the full tracked tree.
- In a colocated repository Reweave prefers JJ and reports a Git fallback
  for unrecognized selectors. JJ reads use one pinned operation with
  `--ignore-working-copy`. Stored `@` can lag live edits. Compare with a
  directory for live files. Conflicted JJ revisions are unsupported.

## Supported languages

Reweave ships declarative Tree-sitter profiles under
`crates/reweave-parse/languages/`.

| Language | Extensions | Highlights |
| --- | --- | --- |
| Rust | `.rs` | Functions, methods, structs, enums, unions, traits, type aliases, impls, modules, fields, variants, bindings, macros and `use` groups; outer docs and attributes stay attached. |
| JavaScript / JSX | `.js`, `.mjs`, `.cjs`, `.jsx` | Functions, generators, top-level arrow/function expressions, classes, methods, fields, top-level bindings, imports and re-exports; `export` wrappers and JSDoc comments stay attached. |
| TypeScript | `.ts`, `.mts`, `.cts` | Same JS declarations plus interfaces, type aliases, enums, namespaces, abstract classes, signatures and `declare` wrappers; accessibility and override modifiers do not break matching. |
| TSX | `.tsx` | TypeScript profile with the TSX grammar for JSX syntax in TypeScript files. |
| Python | `.py`, `.pyi` | Functions, methods, classes, class fields, top-level bindings, `type` aliases and `import`/`from` groups; decorators stay attached and `#` comment groups participate in `--comment-loss`. |
| Typst | `.typ` | `#let` functions and bindings, `#import`/`#include` groups, headings, `#set` and `#show` rules; `#` prefixes and `///` doc comments stay attached. |

Files with other extensions, binary files and inputs above 16 MiB retain
their exact bytes without declaration extraction. Matching stays within
the same language profile (for example, `.js` ↔ `.mjs` match, while
`.js` ↔ `.ts` stay separate).

## Read the results

The default entity view groups changes by declaration and includes residual
source. Use `--view hunks` for local context with original line numbers or
`--view files` for whole-file comparisons and entry metadata. `~` marks
indentation-only lines. `--stat` counts these separately from additions and
deletions. `--path` accepts either path of a move and `--exclude-pure-moves`
hides unchanged relocations. Both filters apply after matching.

Matching is heuristic. `--explain-matches` shows evidence and competitors.
`--strict` drops tentative pairs. Coverage checks account for the bytes on
both sides. They cannot establish a declaration's identity. Multiline
strings and raw blocks keep leading indentation as content rather than
cosmetic whitespace, and indentation-sensitive languages like Python
keep suite indentation as content edits too.

`--format json` writes an unfiltered comparison with source references.
`--self-contained` embeds text and binary payloads. `--pretty` indents the
output. JSON bypasses color and paging. Terminal output supports `--color`
and `--pager` with `auto`, `always` or `never`. Set `REWEAVE_PAGER` or
`PAGER` to choose the pager.

| Mode | Exit 0 | Exit 1 | Exit 2 |
| --- | --- | --- | --- |
| Ordinary review | Success, including differences | Input or command error | Verification failure |
| `diff --exit-code` | Identical inputs | Any difference | Error |

Diagnostic `--no-verify` marks coverage unchecked and cannot be combined
with `--exit-code`. See the [review specification](docs/design/spec/review.md)
and [source attribution](docs/NOTICE.md).

## Build and test

Use Rust 1.98 or later. The default package is `reweave-cli`.

```sh
cargo run --locked -- --help
cargo test --locked --workspace
```

Cargo builds the executable for CLI integration tests. Provider tests use
temporary repositories and require Git. JJ tests run when `jj` is available.

Formatting uses nightly rustfmt for import grouping.

```sh
rustup toolchain install nightly --profile minimal --component rustfmt
cargo +nightly fmt --all
```

[CI](.github/workflows/ci.yml) runs formatting, Clippy, rustdoc, dependency
and style checks, spelling, nextest and doctests. See the workflow for the
exact commands and pinned project lints. [depform.toml](depform.toml)
enforces the [crate boundaries](docs/design/implementation/architecture.md#workspace-and-ownership).
