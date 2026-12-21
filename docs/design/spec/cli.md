# CLI reference

[Product specification](../README.md#product-specification) · [Requirements](overview.md#requirement-index)

Run `reweave` locally without a compiler or network. Examples describe the intended interface. [Review](review.md), [transport](transport.md), [editing](editing.md) and [JJ](jujutsu.md) define the behavior behind the commands.

## Command synopsis

```text
reweave inspect PATH
reweave diff (-r REV | -f FROM -t TO) [--onto TARGET [--out PLAN]]
reweave move ITEM --to PATH [--target TREE] [--out PLAN]
reweave restore (PATCH | -r REV) [--item ITEM] --only KINDS [--target TREE] [--out PLAN]
reweave extract (-r REV | --from FROM --to TO) --out PATCH
reweave transport PATCH --onto TARGET --out PLAN
reweave explain PLAN [--unresolved] [--decisions FILE] [--require-complete]
reweave show (PATCH | PLAN) --op ID --part (before | after | target) [--raw]
reweave place PLAN --op ID (--to PATH | --new-file PATH) [--out FILE]
reweave resolve PLAN --op ID (--keep-target | --accept-incoming | --use-file PATH) [--out FILE]
reweave apply PLAN --target TREE [--decisions FILE] --out RESULT
reweave verify PLAN --target TREE [--decisions FILE] --against RESULT
reweave invert RECEIPT --against RESULT --out TREE
reweave jj analyze -r REV [--out PLAN]
reweave jj export PLAN [--decisions FILE] --out EXPORT
```

The synopsis shows common forms. Brackets indicate optional arguments. [Explicit JJ inputs and native updates](jujutsu.md) depend on the available history evidence and backend capabilities.

## Everyday commands

```sh
reweave diff -r @
reweave diff -r feature --onto main
reweave move parse_expr --to src/expr.rs
reweave restore -r @ --only comment,doc
reweave jj analyze -r @
```

Run these from the project root. Ordinary `diff` reviews a change. The other commands preview a plan with unresolved questions. If JJ history is inconclusive, analysis can return a conflict inventory instead. Without `--out` they need no persistent artifacts. Add `--out PATH` to save the same plan outside the inputs for later inspection, decisions or application. Show how to rerun with pinned revisions when a later action needs a saved plan. Preview never edits source or history.

### Review a change on another base

`diff -r feature --onto main` compares the selected revision to its parent, then projects that change onto `main`. Use the sole-parent and root rules below. For a merge or independent trees use `diff -f base -t incoming --onto target`. Resolve all inputs once. Run verified extraction, transport and terminal explanation with the same IDs, source and decisions as the explicit workflow. Show target-only changes separately. Accept `--unresolved` and `--require-complete`. Reject `--no-verify` and `--exit-code` with `--onto`.

### Move or restore

```sh
reweave move Parser::parse_expr --to src/expr.rs
reweave move src/parser.rs::parse_expr --to src/expr.rs --after parse_atom
reweave restore -r @ --item parse_expr --only location
reweave restore -r @ --only doc,comment --out ../restore-plan
reweave apply ../restore-plan --target . --out ../restored
```

Use `move ITEM` or `move --item ITEM` with `--to PATH` and an optional `--before` or `--after` anchor. Use `restore PATCH` or `restore -r REV` with a required `--only` selection and optional `--item`. Both default to `--target .`. Select `location`, `doc`, `comment`, `attribute`, `assertion` or an exact fragment ID. Use comma-separated kinds for multiple losses.

Bare names, owner-qualified names and path-qualified names must identify one item. For a missing or ambiguous selector, show actionable alternatives and save no guessed plan. Use a parent or exact span to disambiguate. A known item with several possible destinations can still produce a plan. For `restore -r` use the parent rules of `diff -r` and show the stored revision separately from the live target. For `apply` supply the same target used for planning. [Move and recovery rules](editing.md) explain which version each selector addresses.

```sh
reweave move --target target --item 'src/expr.rs#fn:parse_expr' --to src/stmt.rs --before parse_stmt --out work/move
reweave restore work/patch --target current --item 'a.rs#fn:read_token' --only doc,comment --out work/restore
reweave restore work/patch --target current --item 'a.rs#fn:read_token' --only location --out work/back
```

### Inspect a stored JJ conflict

`jj analyze -r @` reads the stored revision without snapshotting. Discover its target parent and original change using [JJ lineage evidence](jujutsu.md#recover-the-incoming-change). Show the resolved roles. If discovery is inconclusive, list the available evidence and an explicit command to supply the missing revisions. Keep the live workspace untouched.

For explicit revisions, checked export and the conditional `jj apply` capability, see [JJ inputs and capabilities](jujutsu.md#inputs-and-capabilities).

## Review and inspection

```sh
reweave inspect src/parser.rs
reweave inspect src --json
reweave diff -f before -t after
reweave diff -r HEAD
reweave diff -R ../project -f HEAD~1 -t HEAD --view files --stat
reweave diff -f '@-' -t '@' --view hunks --explain-matches
reweave diff -f before -t after --comment-loss --relocations
reweave diff -f before -t after --strict --exclude-pure-moves
reweave diff -f before -t after --format json --self-contained --pretty
```

| Input or switch | Behavior |
|---|---|
| `inspect PATH [--json]` | Show files, entry kinds, lengths, hierarchy, names, syntax kinds, roles, lexical parents, owner hints, core/full/header/body ranges, owned fragments, child slots, parser diagnostics and reconstruction checks. Force actual extraction. |
| `-f/--from` with `-t/--to` | Require both endpoints when either is supplied. Accept files, directories, revisions and mixed path/revision pairs. An existing path wins. An explicit filesystem path that cannot be read is an input error. |
| `-r/--rev`, alias `--ref` | Compare a single revision with its sole parent or the empty tree for a root. A merge needs two explicit endpoints. Mutually exclusive with the from/to pair. |
| `-R/--repository`, alias `--repo` | Select revision context even from outside the repository. Resolve from a nested path to the repository root. Paths supplied as source endpoints remain relative to the caller. |
| `--strict` | Exclude tentative primary pairs. Retain evidence of alternatives. Ordinary review can show labeled tentative pairs. Transport always requires strong or explicitly confirmed identities. |
| `--explain-matches` | Show support and conflicting evidence, confidence state, margin method, recognized limits and possible alternatives. |
| `--view entity\|hunks\|files` | Choose a terminal projection. Default to entity. Use file view for complete file context and unsupported syntax. |
| `--relocations`, alias `--relocation-map` | Append destination-to-source movement groups and owner transitions. |
| `--comment-loss`, aliases `--lost-comments` and `--comment-diff` | Show the complete before/after comparison of comment groups. |
| `--exclude-pure-moves` | Terminal-only. Hide changes explained solely by relocation or inherited motion. Keep renames, reorders and content changes. Reject this filter with canonical diff JSON. |
| `--path PATTERN` | Match an old or new path for presentation. Include both endpoints of a visible move. Keep the global search intact. |
| `--stat` | Show raw file or entity-aligned counts according to view. |
| `--format terminal\|json`, `--pretty`, `--self-contained` | Default to terminal. Stream compact JSON unless pretty printing is requested. The self-contained form includes all source. Reject JSON-only flags with text output. |
| `--no-verify` | Diagnostic two-tree review only. Continue with visible failed or unchecked coverage, never represent it as verified. Cannot export a patch, authorize writes or bypass application checks. |
| `--exit-code` | Difference-sensitive mode for two-tree review, with the separate status convention below. |
| `--color auto\|always\|never` and `--pager auto\|always\|never` | Control terminal presentation. Machine and raw output always bypass both. |

Discover the nearest repository, preferring JJ when colocated. Report the selected provider and full resolved IDs. For ordinary two-tree review only, allow a colocated Git fallback for unrecognized JJ revision syntax when both endpoints resolve unambiguously in Git. Report the fallback. Never reinterpret a JJ conflict, failed capture or ambiguous selector as a Git revision. Explicit JJ recovery always stays in JJ.

For directories the default scope includes live and untracked entries except VCS administration paths. Supply `--exclude PATTERN` repeatedly to omit entries from capture or `--scope review` to additionally skip `target`, `node_modules`, `.venv` and `__pycache__`. Report exclusions and bind scope into the snapshot identity. Apply the same scope when rechecking a target. Scope options cannot be used to hide changes during verification.

Capture the complete tracked tree for a revision. Path filters affect display only. Stored JJ `@` can lag live changes. Use a directory endpoint for live files. Show applicable scope differences for mixed endpoints. See [review presentation](review.md#review-presentation) for view details.

## Transport and decisions

Here `base`, `incoming` and `target` are separate input directories. `work` is outside all three. `ADD_ID` is the stable ID returned for the new function. A plan includes source blobs so that a later command can recover exact source without reopening the inputs.

```sh
reweave extract --from base --to incoming --out work/patch
reweave transport work/patch --onto target --out work/plan
reweave explain work/plan --format agent --unresolved
reweave explain work/plan --format json
reweave show work/plan --op "$ADD_ID" --part after --raw

reweave place work/plan --op "$ADD_ID" --to src/expr.rs --after parse_expr --out work/place.json
reweave place work/plan --op "$ADD_ID" --new-file src/lambda.rs --out work/new.json
reweave apply work/plan --target target --decisions work/place.json --out work/result --receipt work/receipt
reweave verify work/plan --target target --decisions work/place.json --against work/result
reweave invert work/receipt --against work/result --out work/recovered
```

| Command | Inputs and result |
|---|---|
| `extract` | Accept a from/to pair or single revision. Verify exact replay. With `--thin` explicitly declare omitted base blobs. |
| `transport` | Load the patch and `--onto` endpoint. For thin input require `--base` matching the bound digest. Save a plan containing all sources and unresolved groups. |
| `explain` | Read a plan, optionally evaluate `--decisions FILE` without writing, and render `terminal`, `agent` or `json`. `--unresolved` affects visibility only. `--require-complete` tests global completion. |
| `show` | Read a plan or patch and retrieve a unique operation part. Target source requires a plan. |
| `place` | Bind an existing gap or new destination to the outstanding placement question and preview it. Save answers with `--out`. |
| `resolve` | Answer a content or deletion question and preview the result. Save answers with `--out`. |
| `apply` | Recheck current target and all choices. Publish to fresh `--out` after verification. Use `--receipt PATH` or an adjacent `<out>.receipt` bundle. |
| `verify` | Check the actual tree supplied via `--against` independently against the plan, target and decisions. Do not rely on a receipt. |
| `invert` | Recover the original target from the receipt and exact result. Refuse a changed result. |
| `jj analyze`, `jj export`, `jj apply` | Analyze original parent/child, target and current revisions. Export checked effects outside the workspace or explicitly request a supported guarded history update. |

### Answer decisions in the terminal

Run from outside the repository with `-R` or keep `work` outside the tracked tree. In the competing-deletion variant of [F07](scenarios.md#f07), review D independently of placement A. Here `D`, `A` and `E` stand for unique operation prefixes. The last example illustrates a separate overlapping edit.

```sh
reweave diff -R project -r feature --onto main --out work/plan
reweave resolve work/plan --op D --keep-target
reweave resolve work/plan --op D --accept-incoming --out work/delete.json
reweave place work/plan --op A --to src/expr.rs --after parse_expr \
  --decisions work/delete.json --out work/choices.json
reweave explain work/plan --decisions work/choices.json --require-complete
reweave resolve work/other-plan --op E --use-file merged.rs
```

Choose exactly one answer offered for the selected question.

| Answer | Effect |
|---|---|
| `--keep-target` | Retain target content or absence. Record the rejected incoming operation as dropped with the reason “caller chose to keep target”. Allow a more specific `--reason TEXT`. |
| `--accept-incoming` | Authorize the incoming edit or deletion against the reviewed target preimage. Show exactly which target changes would be overwritten. |
| `--use-file PATH` | Read exact replacement bytes for the displayed conflict range, including any final newline. Bind those bytes to the answer. A later edit of PATH cannot change it. |

`resolve` and `place` preview the affected source and remaining questions. Without `--out` they save nothing. Use `--decisions FILE` to extend prior answers and `--out FILE` to write a fresh combined decision file. Use `--question KEY` when an operation has multiple applicable questions. Reject stale bindings, duplicate answers, incompatible choices and attempts to bypass identity or placement checks. Neither command applies edits.

### Placement and identity

Existing placements take a parent plus a unique before/after anchor or a uniquely legal gap. New-file placements require absence. For a file created by the incoming split, select its planned parent and anchor from the offered choices. Use `--question KEY` with `place` or `show --part target` to select a specific target-only child under the container removal. Require the key when the selection would otherwise be ambiguous. Decision files support multiple answers with the full plan digest, unique operation ID and question key pairs, typed choices and any reason, location guards or exact merged bytes. A drop requires a reason. A change to original identity creates a new extraction. Changing target identity requires a fresh plan. Neither can silently reuse stale answers.

Use `--constraints FILE` on `diff`, `extract` or `transport` for required and forbidden pairs bound to the corresponding two trees. Use unique full locators for automation. Interactive short prefixes are accepted only if unambiguous. No decision is required for an already complete plan. A missing required decision blocks publication.

## Output and retrieval

### Streams and output safety

Auto color requires terminal stdout, no `NO_COLOR` and a non-dumb `TERM`. Auto paging requires terminal stdout. Resolve `REWEAVE_PAGER`, then `PAGER`, then `less -R`. An empty override disables paging. Pass arguments directly without shell evaluation. Fall back to direct output when the pager cannot start and handle a reader quitting early. Keep diagnostics on stderr. Escape terminal controls in paths and source, and choose Markdown fences longer than embedded runs. Never interpret source as instructions.

### Agent and JSON outputs

Sort plan rows by original path, source offset, kind and full ID. Use C coordinates for additions. Display the layout summary, total and visible counts, the decision reason, alternatives, mapped neighbors, dependencies, before/after/target slices and a usable next action. The full view contains one heading per operation, including satisfied effects and removals. Identify target-only work affected by each operation, with exact payload references and any risk of loss or resurrection. List each open question separately under its operation. In [F16](scenarios.md#f16) the target-only addition appears under the old file’s removal and contributes no incoming addition. Use full IDs for machine consumption.

Include all actionable text by default. For opaque data, unsafe display or an explicitly limited payload, give byte length, digest, omitted count and an exact retrieval command. `show --part before|after|target --raw` writes the requested original bytes with no decoration or implicit LF. Distinguish absent source from a present zero-byte payload.

| Projection | Required machine fields |
|---|---|
| All | `schema_version`, `kind`, tool identity, endpoint digests, scope, grammar/profile and policy identifiers, diagnostic list and verification state |
| Inspect | File records, local IDs, parent and owner, spans, ordered layouts, token or diagnostic ranges, reconstruction result |
| Diff | Both inventories, file IDs, paths, lengths, hashes, kinds, modes, entity tables, matches and alternatives, root pairs, structural facts, comparisons and exact scripts, coverage |
| Plan | Patch and plan digests, target identity, original operation IDs, dispositions, reason codes, choices, guards, evidence, dependencies, payload references, filters, visible IDs, omitted count and complete totals |
| Verification | Per-ID findings and ranges, authorized changes and drops, unmatched effects, actual result digest and completion state |

Version each projection by kind. Emit one UTF-8 JSON value followed by LF. Compact diff records carry resolvable references into identified snapshots. The self-contained form includes UTF-8 text or exact byte arrays for binary data and enough layout information for independent reconstruction. Pretty printing changes whitespace only. Canonical diff JSON is unfiltered. Filtered plan JSON must preserve full identity, global totals and an explicit scope for every omission.

## Exit contract

Reject `--no-verify` together with `--exit-code`. A diagnostic result cannot be used to signal verified equality.

| Mode | 0 | 1 | 2 |
|---|---|---|---|
| Normal commands | Successful review or analysis, even with open choices, or verified write | Invocation, missing requested input, format, provider, I/O or internal failure | Blocked write, stale precondition, failed verification or open questions under `--require-complete` |
| `diff --exit-code` only | Identical scoped inventories and bytes | Any difference including an empty addition or mode change | Command, input or verification failure |

Normalize argument parser errors to the selected convention. A reduced history inventory can succeed only when explicitly labeled and the requested inputs were read. Never mix progress, pager output, style codes or error text into machine stdout.
