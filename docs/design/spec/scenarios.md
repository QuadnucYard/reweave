# Acceptance scenarios

[Product specification](../README.md#product-specification) · [Requirements](overview.md#requirement-index)

These cases define observable behavior. Commands are examples and the terminal excerpts illustrate required information. The [test harness](../implementation/testing.md) checks the same cases against independent expectations. In revision examples, `@` is the stored change and `.` contains its current source.

| Workflow | Cases |
|---|---|
| Move or recover source | [F01](#f01) single move · [F02](#f02) selected losses · [F10](#f10) undo location · [F17](#f17) partial loss |
| Transport a change | [F07](#f07) split target · [F16](#f16) incoming split |
| Resolve a JJ conflict | [J01](#j01) incoming edits · [J07](#j07) incoming split · [other histories](#other-jj-histories) |

## F01

### Move a function

**Inputs.** Start with `fn read(){lex();}` in `a.rs`. Put an unrelated `fn keep(){}` in `b.rs`.

```sh
reweave move a.rs::read --to b.rs --after keep
```

**Expected result.** Preview one explicit move with no local edit. On application preserve `keep`, leave `a.rs` present and place `read` once. A subsequent review must distinguish this move from independent removal and addition.

**Variants.** Review a change moving the function into a newly created file while retaining `a.rs`. Expect the same single move. Separately rename the entire original file. Report one file move with its children inheriting the location change.

## F02

### Recover selected losses

Start with the following `a.rs` and a present empty `b.rs`. Each displayed line ends in LF.

```rust
/// Read the next token.
#[inline]
fn read_token() {
    // Skip leading spaces.
    skip_spaces();
    debug_assert!(valid());
    read();
}
```

In the incoming change, move the function to `b.rs`, empty `a.rs`, remove the doc, attribute, internal comment and assertion, then replace `read();` with `read_fast();`.

```sh
reweave restore -r @ --item read_token --only doc,comment
```

**Expected analysis.** Offer four independent losses. Only the doc and comment are selected. The resulting `a.rs` is empty and `b.rs` contains exactly

```rust
/// Read the next token.
fn read_token() {
    // Skip leading spaces.
    skip_spaces();
    read_fast();
}
```

On the same unrepaired input, choosing `location` alone puts the shortened, edited function back into `a.rs` with none of the four losses restored and leaves `b.rs` empty. Removing `skip_spaces();` too must block automatic restoration of its comment. Restoring a previously shifted copy must never duplicate it.

## F10

### Undo a move after a rename

Move `fn read(){lex();}` from `a.rs` to `b.rs`, rename it to `read_fast` and change the body to `lex_fast();`. Leave the original gap unoccupied.

```sh
reweave restore -r @ --item read --only location
```

**Expected result.** Select the original name and return `fn read_fast(){lex_fast();}` to the original gap. Keep subsequent edits. If the parent disappears or the anchor cannot be recovered uniquely, ask for review before moving anything.

## F17

### Recover one line of a longer comment

Start with this LF-terminated function in `a.rs`.

```rust
/// Parse an expression.
/// Requires a nonempty token stream.
/// Advances the cursor.
fn parse() { read(); }
```

Move it to `b.rs`, remove just the second line and change the declaration to `fn parse_fast() { read_fast(); }`.

```sh
reweave restore -r @ --item parse --only doc
```

**Expected recovery.** Selecting the missing doc fragment must insert exactly the original second line between the surviving lines in `b.rs`. Keep the current name, body and location. Repeating the analysis must find no remaining loss. Apply the same check to a consecutive group of ordinary `//` comments inside the body.

Use the continuing owner, attachment and unique surviving context to locate a partial loss. If the surrounding lines have been rewritten so the gap is uncertain, show both versions and request review. If the missing text now belongs to another declaration, report the changed attachment even when repository-wide text counts match. Leave both owners untouched until the caller resolves the ambiguity.

## F07

### Carry edits onto a split target

Use the [base, incoming and target roles](overview.md#following-a-change) for directories `base`, `incoming` and `target`. The same case can use a single incoming revision based on B.

All files below are non-executable regular files, UTF-8 with one LF after every line. Paths are relative to each tree. Unlisted entries are absent. These are syntax fixtures with intentionally undefined helpers.

**B · `src/parser.rs` · 134 bytes**

```rust
fn parse_expr() { read_expr(); }
fn parse_atom() { read_atom(); }
fn parse_stmt() { read_stmt(); }
fn parse_block() { read_block(); }
```

**C · `src/parser.rs` · 172 bytes**

```rust
fn parse_expr() { read_checked(); }
/// Parse a lambda expression.
fn parse_lambda() { read_lambda(); }
fn parse_stmt() { read_stmt(); }
fn parse_block() { read_block(); }
```

**T · `src/expr.rs` · 66 bytes**

```rust
fn parse_expr() { read_expr(); }
fn parse_atom() { read_atom(); }
```

**T · `src/stmt.rs` · 68 bytes**

```rust
fn parse_stmt() { read_stmt(); }
fn parse_block() { read_block(); }
```

```sh
reweave diff -f base -t incoming --onto target
```

```text
Incoming changes     3 total     2 ready     1 needs placement
Target layout        parser.rs → expr.rs, stmt.rs

EDIT    parse_expr     expr.rs     read_expr() → read_checked()
REMOVE  parse_atom     expr.rs     unchanged since the base
ADD     parse_lambda   choose a destination
        left anchor    parse_expr in expr.rs
        right anchor   parse_stmt in stmt.rs

/// Parse a lambda expression.
fn parse_lambda() { read_lambda(); }
```

### Required analysis

Pair the three surviving B declarations with C. Pair all four B declarations with T. The incoming ledger has exactly three logical operations. E, D and A are local aliases for full IDs. Ranges use zero-based half-open byte offsets.

| Alias | Incoming effect | Target evidence | Disposition |
|---|---|---|---|
| E | Edit `parse_expr`. B `[18,29)` contains `read_expr()` and C `[18,32)` contains `read_checked()`. | Unique unchanged continuation in `expr.rs` | `ready` |
| D | Remove `parse_atom`. The original line including its separator is B `[33,66)`. | Same line in `expr.rs` at `[33,66)`, compatible scope | `ready` under follow-moves |
| A | Add `parse_lambda`. The complete source is C `[36,104)`, including the doc and final LF. | Left neighbor `parse_expr` maps to `expr.rs` and right neighbor `parse_stmt` maps to `stmt.rs`. | `needs_decision` with `placement-required` |

The old slot alone cannot turn D and A into a rename. A file-level match cannot choose the destination. Target moves do not add operations. The reviewed payload can include an associated separator even when the parent owns that byte. Account for that separator once. Before A is resolved, analysis succeeds and application publishes nothing.

With `explain PLAN --unresolved` the report still identifies the omitted work. The full view includes the edit hunk and complete deleted line.

```text
3 incoming changes · 2 ready · 1 needs placement · 0 satisfied
1 visible · 2 omitted
src/parser.rs → src/expr.rs, src/stmt.rs

[A] Add parse_lambda · placement-required
Incoming src/parser.rs lines 2–3
Previous parse_expr in src/expr.rs
Next     parse_stmt in src/stmt.rs
Choose a file and anchor or create a file.

/// Parse a lambda expression.
fn parse_lambda() { read_lambda(); }
```

### Two valid decisions

**Placed** — Insert A immediately after E in `src/expr.rs`. U contains the following 104-byte file and the unchanged `src/stmt.rs`.

```rust
fn parse_expr() { read_checked(); }
/// Parse a lambda expression.
fn parse_lambda() { read_lambda(); }
```

**New file** — U contains `src/expr.rs` with just the edited first line (36 bytes), `src/lambda.rs` with exactly C `[36,104)` (68 bytes), and unchanged `src/stmt.rs`. Flag module registration and import checks. Neither variant recreates `src/parser.rs`.

**Competing deletion** — Replace T's `read_atom()` with `read_atom_checked()`. E stays ready. D requires `delete-edit` with the original and changed definitions. A still needs a destination. Choosing a location for A cannot authorize D.

## F16

### Carry a split onto independent edits

Keep F07’s B and exchange C and T. The incoming change splits the file. The target still has `parser.rs`, where it edits `parse_expr`, removes `parse_atom` and adds the documented `parse_lambda`.

```sh
reweave diff -f base -t target --onto incoming
```

The reversed comparison exposes two questions.

```text
Move parse_atom        Target removed it. Retain the deletion or restore it?
Remove src/parser.rs   Target added parse_lambda. Choose its destination.
```

- Report the incoming moves and file changes. Show the three independent target changes separately. Preserve the original operation IDs when planning against different targets.
- Carry the current `parse_expr` with `read_checked()` into `expr.rs`. Flag the move of the deleted `parse_atom` for review. Never silently recreate it.
- Show the complete 68-byte `parse_lambda` and both mapped neighbors. Ask where it belongs before removing `parser.rs`. Choosing a destination leaves the deletion question open.
- With an explicit decision to retain the deletion and place the addition after `parse_expr`, require exactly F07’s **Placed** tree. Verify the doc occurs once, the old file is absent and the target edit survives. Before both answers, publish nothing.

## J01

### Recover edits from a stored conflict

Rebase the incoming change in [F07](#f07) onto the split target. Inspect the resulting stored revision.

```sh
reweave jj analyze -r @
```

**Expected analysis.** Recover E, D and A even when only `src/parser.rs` conflicts. Locate the changed and removed functions in the clean destination. Show both neighbors of the documented addition. Count conflict paths separately from operations. With the placement decision, the verified export must reproduce the selected F07 tree including explicit deletions. Inspection and export do not change the workspace or history.

## J07

### Recover a split from a stored conflict

Rebase the incoming split in [F16](#f16) onto the unsplit target. Save the recovered plan outside the workspace.

```sh
reweave jj analyze -r @ --out ../split-plan
reweave explain ../split-plan --unresolved
```

**Expected analysis.** Recover the split as incoming. Display the target-only changes and both decisions. Neither answer alone permits export. After both F16 choices, the checked overlay must produce the **Placed** tree while preserving unrelated work in the stored revision.

## Other JJ histories

| ID | Setup and check |
|---|---|
| J02 | Add a clean destination outside the conflict, a target-only edit and a second conflict. Preserve both the edit and unrelated signed terms. |
| J03 | Manually change part of R and leave a distinct live workspace edit. Preserve or flag the stored resolution, identify the live/stored distinction and prove inspection made no changes. |
| J04 | Hide a predecessor, supply two plausible originals, then exercise a multi-sided conflict with absence. Expose uncertainty or inventory. No guessed application. |
| J05 | Rebase three changes that edit a body, add a function and change its docs in sequence. Assert each tree, parent, author, description and change ID. Pause on the second and validate resume. |
| J06 | Advance a repository operation after planning and again between initial guard and transaction. Refuse the stale update. Compare all revisions, workspace bytes and bookmarks to the state after the independent operation. |
| J08 | Compare automatic discovery with explicit B/C/T/R for a known rewrite. Then hide or fork the original lineage. Require actionable inventory and no guessed plan. Keep unsnapshotted work intact. |

The remaining [regression cases](../implementation/testing.md#regression-inventory) exercise individual boundaries such as duplicate matches, malformed inputs and failures during publication.
