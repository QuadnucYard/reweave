# Test harness and evaluation

**Proposed implementation** · [Requirements R01–R17](../spec/overview.md#requirement-index) · [Design decisions](../plan/decisions.md)

The [acceptance scenarios](../spec/scenarios.md) define expected results. These checks describe how to test them independently. [Delivery coverage](../plan/milestones.md#coverage-and-release-controls) maps IDs to planned work.

Reweave compares an original base **B** with an incoming child **C**, then plans the resulting operations on a separate target **T**. An application produces **U**. JJ scenarios also have a stored revision **R**, possibly conflicted. The harness must distinguish correct correspondence, correct output and correct communication. A test can pass on one of these and fail on the others.

## Independent oracles

| Question | Oracle | Defect it must detect |
|---|---|---|
| What did Reweave understand? | Hand-authored correspondences, forbidden pairs, structural facts, source ranges, logical operations and decisions | A replacement at a vacated slot mistaken for a rename |
| What changed? | Independently materialized expected trees and a direct inventory and byte comparator | A dropped doc, extra empty file, invalid mode or duplicated addition |
| What did a caller learn? | Reviewed snapshots plus independent Markdown, JSON and raw retrieval checks | A filtered report that hides a conflict or truncates required source |

Keep expected operations and trees immutable during tests. Never populate them by accepting renderer output or copying engine results. Assert both exact byte coverage and semantic findings. One cannot establish the other.

## Package and entry points

```text
crates/reweave-tests/
  src/
    case.rs          strict fixture decoding and selector resolution
    tree.rs          independent materialization, inventory and byte comparison
    run.rs           public library and subprocess drivers
    check.rs         pair, operation, guard and outcome assertions
    reports.rs       renderer and consumer checks
    history.rs       disposable Git and JJ repositories
    generate.rs      independent small-tree model
  tests/
    features.rs      scenario-driven behavior
    reporting.rs     scenario-driven and isolated renderers
    properties.rs    generated invariants
    jj.rs            real operations and graph assertions
  fixtures/
    scenarios/split/parallel-add-remove/
      case.toml
      base/src/parser.rs
      incoming/src/parser.rs
      target/src/{expr,stmt}.rs
      expected/placed/src/{expr,stmt}.rs
      expected/new-file/src/{expr,stmt,lambda}.rs
      reports/{agent,terminal}.snap
    renderer/
    histories/
```

Use `datatest-stable` with `harness = false` in both file-driven targets. Match only scenario paths ending in `/case.toml`. Load files at runtime, once per target. Register synthetic projections from the renderer subtree separately. Keep ordinary Rust test binaries for generated cases, CLI flows and histories. CI compares discovered paths against an independent manifest walk, rejects duplicates and fails if an enabled suite has zero cases. Keep destructive mutations in fresh temporary copies.

Use a strict versioned TOML schema with `serde`, unknown fields denied at every level. Disallow inconsistent optional groups. A two-tree case can omit T and application expectations. A transport case must supply T, a complete partition of operation labels and expected reasons for open rows. Each application selects a fresh target and a full expected tree. Support explicit forbidden pairs, expected structural flags, exact lost spans, dependency edges, ambiguity groups, metadata and negative variants.

```rust
fn load_case(path: &Path) -> Result<Case, FixtureError>;
fn materialize(case: &Case, side: Side, temp: &Path) -> Result<Inventory, FixtureError>;
fn compare_trees(expected: &Inventory, actual: &Path) -> Result<(), TreeMismatch>;
fn run_feature(case: &Case, driver: &Driver) -> Result<(), CaseFailure>;
fn check_report(case: &Case, output: &[u8], format: Format) -> Result<(), CaseFailure>;
```

Inventory entries hold relative path components, file kind, mode, exact content or link target. Use independent filesystem calls and byte slicing. Compare the union of paths first. Report missing and extra entries including empty files, then type, mode, target, length, first differing byte and a short escaped context. Do not call the production walker, pretty printer or patch executor for expected results.

Mark byte-sensitive fixture paths `-text` in `.gitattributes`. An absent path means absent. Represent links, mode bits and platform-only names with explicit fixture metadata outside the tree. Record platform capability skips separately from passes. Never treat conflict marker fixtures as substitutes for real history.

## F07 fixture

Materialize the [canonical inputs and expected trees](../spec/scenarios.md#f07) in full in the directories named by the manifest. Preserve the specified line endings and absence of unlisted entries. Author expected bytes independently of the engine. E, D and A below are local test labels.

```toml
version = 1
case = "split/parallel-add-remove"
language = "rust"

[trees]
base = "base"
incoming = "incoming"
target = "target"

[expect]
exact_logical_operations = true
ready = ["E", "D"]
needs_decision = ["A"]
satisfied = []
forbid_unattached_edits = true

[[matches]]
from = "base/src/parser.rs#fn:parse_expr"
to = "target/src/expr.rs#fn:parse_expr"

[[matches]]
from = "base/src/parser.rs#fn:parse_atom"
to = "target/src/expr.rs#fn:parse_atom"

[[matches]]
from = "base/src/parser.rs#fn:parse_stmt"
to = "target/src/stmt.rs#fn:parse_stmt"

[[matches]]
from = "base/src/parser.rs#fn:parse_block"
to = "target/src/stmt.rs#fn:parse_block"

[[forbidden]]
from = "base/src/parser.rs#fn:parse_atom"
to = "incoming/src/parser.rs#fn:parse_lambda"

[[operations]]
label = "E"
kind = "edit"
source = "base/src/parser.rs#fn:parse_expr"
destination = "target/src/expr.rs#fn:parse_expr"
before = "read_expr()"
after = "read_checked()"

[[operations]]
label = "D"
kind = "remove"
source = "base/src/parser.rs#fn:parse_atom"
destination = "target/src/expr.rs#fn:parse_atom"
payload_lines = [2, 2]

[[operations]]
label = "A"
kind = "add"
source = "incoming/src/parser.rs#fn:parse_lambda"
payload_lines = [2, 3]
reason = "placement-required"
left = "target/src/expr.rs#fn:parse_expr"
right = "target/src/stmt.rs#fn:parse_stmt"

[[applications]]
name = "placed"
place = "A"
after = "target/src/expr.rs#fn:parse_expr"
expected_tree = "expected/placed"

[[applications]]
name = "new-file"
place = "A"
new_file = "src/lambda.rs"
expected_tree = "expected/new-file"

[reports]
terminal = "reports/terminal.snap"
agent = "reports/agent.snap"
json_roundtrip = true
unresolved_only = ["A"]
```

Selectors specify tree, relative path, kind and name. Add parent or byte-range qualifiers for repeats. Require uniqueness, check selected source against literal bytes, and bind aliases to full operation IDs by the observed source and kind. Never bind by index, sort order or short display ID. Reject duplicate aliases, contradictory statuses, unused expectations, unknown decision targets and paths outside the scenario. Mutate each invalid condition to prove the loader rejects it.

`payload_lines` is one-based and inclusive. Slice the original input independently, retaining the last terminator if present. D must retrieve B `[33,66)`. A must retrieve C `[36,104)` including the doc and LF. E's strings are exact local contexts. Allow a smaller byte edit only when replay produces those contexts. Count dependent separator edits separately from the three logical rows.

### Execution sequence

1. Snapshot input inventories. Use the public engine API to inspect, compare and extract. Check B → C primary pairs, forbidden pairs, ambiguity, structural properties and the exact operation set. Independently sweep both sides and replay to C including all metadata. Reverse to B.
2. Serialize the patch and reload it in another process with B and C inaccessible. Transport onto T. Assert all four B → T matches, the two ready rows and one open row, the reason and both mapped neighbors. The target split contributes zero incoming moves.
3. Run `reweave explain` on the saved plan and fetch A through `show --op ID --part after --raw`. Assert the exact 68-byte result. Confirm ordinary analysis exits 0 and the incomplete plan with `--require-complete` exits 2.
4. Call `apply` without a decision. Require exit 2, unchanged inputs and no output. Run each placement independently. Compare all paths, modes and bytes. Require the original IDs in the receipt and one module follow-up for the new file. Invert the receipt and compare to T.
5. Run `verify` independently on the expected tree and on a mutated copy for each fault. Remove the doc, duplicate A in a third path, restore the old E body, resurrect D and change an unrelated statement. Assert the precise failing ID or unmatched change and exit 2. A forged receipt cannot change the findings.
6. Change only T's `read_atom()` to `read_atom_checked()`. Require E ready, D open with `delete-edit` and both source versions, and A still open with its two anchors.
7. Reverse enumeration, change worker count and rerun. Compare canonical IDs, dispositions, evidence order, output trees and unfiltered totals. Compare all three input inventories again.

## Regression inventory

Each case has independent source data and an observable expected result. Where a row contains variants, run each variant separately. Use smaller failures to isolate defects before debugging combined fixtures.

| ID | Setup or mutation | Required assertion |
|---|---|---|
| F01 | [Move a function](../spec/scenarios.md#f01) | Compare explicit and inherited moves across all three variants. |
| F02 | [Recover selected losses](../spec/scenarios.md#f02) | Test each independent loss, conditional scope rejection, stale reuse and a recomputed no-op. |
| F03 | Move a module, change one nested function and reorder `A B C D E` to `B C A E D` | One explicit parent move, inherited children, one local edit and two relative repositionings. |
| F04 | Rename `Parser` to `Cursor` and split methods between two impls with wrapper comments | Methods continue independently. Check each header, delimiter and detached comment once. |
| F05 | Keep an unchanged original plus a copy, then remove distinguishing evidence from two identical twins | Preserve the supported original. Expose the copy. Abstain on the tie, including equal bytes. |
| F06 | Move a distinctive body away, put a different same-name body at the old path, exchange two names, then add conditional twins | Prefer supported global continuations or show ambiguity. No unsafe automatic match. |
| F07 | [Parallel addition and removal](../spec/scenarios.md#f07) | Run the [execution sequence](#execution-sequence). |
| F08 | Keep half a file and split the rest, reverse for consolidation, change an import, add an empty file and a detached comment | Explain aggregates, preserve residuals and inventory. No invented adjacency across a child. |
| F09 | B body `a();b();`, C edits `a` to `x`, T moves it and edits `b` to `y` | Result `x();y();`. Same edit is satisfied. Distinct edits at `a` or insertions at one offset conflict. Test divergent destinations separately. |
| F10 | [Restore location](../spec/scenarios.md#f10) | Check the current name and body, then invalidate the parent or anchor. |
| F11 | Delete a comment's anchor, repeat its statement, shift the same comment or change it elsewhere | Preserve review evidence. No guessed placement or duplicate insertion. |
| F12 | UTF-8 BOM, tabs, CRLF, no final LF, invalid UTF-8, binary, malformed syntax and parser limit | Exact reconstruction and replay. Report unsupported structure. Never lose oversized bytes. |
| F13 | Stale target, changed scope, corrupt blob, invalid path, symlink escape, case collision or failed publication | No published partial tree or input change. Distinguish stale, invalid data and I/O. |
| F14 | Choose a new path outside the inferred split | Honor explicit placement, retain doc and call out semantic follow-up. Reject an existing destination. |
| F15 | Combined parser refactor below | Assert every named pair, loss and reorder, plus complete wrapper and file accounting. |
| F16 | [Incoming split](../spec/scenarios.md#f16) | Exercise each answer alone and both together. Compare the result to the independently authored F07 placed tree. |
| F17 | [Partial comment recovery](../spec/scenarios.md#f17) | Compare exact source for both comment kinds. Repeat with changed anchors and changed attachment. |

**F02 line checks.** Number the [original file](../spec/scenarios.md#f02) from 1. C has empty `a.rs`. Its `b.rs` contains lines 3, 5, 7 and 8 with `read();` changed to `read_fast();`. On C, `--only doc,comment` must put lines 1, 3, 4, 5, 7 and 8 in `b.rs` keeping the faster call. `--only location` on a fresh C puts only the edited four lines in `a.rs` and empties `b.rs`. Removing line 5 as well leaves the comment pending. Separately test explicit restoration of attribute and assertion, conditional scope rejection, a stale saved action and a recomputed no-op.

**F15 source recipe.** In `parser.rs` create `struct Parser` with `tokens: Vec<Token>`, enum `Type` with `Named(Name)` before `Tuple(Vec<Type>)` and one impl with methods `parse_expr`, `parse_stmt`, `parse_type` and `recover`. Move the renamed `Cursor` type and first method to `cursor.rs`, the second to `stmt.rs` and enum and third to `types.rs` in separate impls. Preserve the field. Reverse variant order. Keep the expression body `self.parse_primary()` but remove `/// Guarantees forward progress.` and `#[inline]`. Replace the statement's brace checks and `self.parse_items()` with `Stmt::Block(self.parse_block())`, adding a helper that calls `self.parse_items()`. Drop `debug_assert!(self.has_tokens());` and change `self.parse_named_type()` to `self.parse_type_expr()`. Delete `recover`. Require all three method continuations in review, including tentative labels where warranted, a renamed type, one field continuation, the enum and both variants, one relative reorder, one helper addition and one method deletion. Check literal deleted source per owner. Tentative edges still block writes.

## Interface and projection tests

Use `insta` with explicit per-case snapshot names and paths for terminal and agent output. Create synthetic report values for empty data, long paths, repeated names, multiple destinations, interrupted history, embedded Markdown fences, Unicode, control bytes, limited payloads and mixed line endings. Render at 60 and 120 columns with color off. Test color separately.

Keep executable tests in `crates/reweave-cli/tests/` and use Cargo’s `env!("CARGO_BIN_EXE_reweave")` with a byte-preserving subprocess driver. Pass that path to shared helpers when needed. A missing executable fails the test. Capture exit, stderr and stdout independently. Never apply path normalization, wildcard matching or newline conversion to raw output.

| ID | Inputs | Assertions |
|---|---|---|
| P01 | Compare two file paths, two directories, revision to live path and reverse. Test missing, repeated and mutually exclusive options and paths with spaces. | The selected provider and scope are visible. Ordinary analysis returns 0. Invalid invocation returns 1. In difference-sensitive mode require 0 identical, 1 different and 2 error. Isolate both added empty file and executable-bit-only cases. |
| P02 | Git root, single parent, merge, duplicate blobs, nested directory, external `-R` and a colocated JJ store with a relative Git target | Root compares against empty. `-r` reads the correct parent. Merge needs explicit endpoints. Preserve full paths, binary bytes, modes and symlinks. No reads from the wrong repository. |
| P03 | `inspect --json` on inner docs, outer attributes, body comments, named fields in enum variants, nested modules and malformed files | Verify hierarchy, local IDs, exact full/core/header/body spans, child and gap order, complete comments, diagnostics and reconstruction. Inject crossing extents and zero-width nodes into forest tests. |
| P04 | Move field `x: Code` from `Alpha` to `Beta`, change `pub(crate)` to `pub`, repeat associated types under separate impls, compare different file types | Field continuity and owner change appear in the relocation map. No cross-language or unrelated associated-item pair. Ordinary review labels tentative pairs. Strict mode excludes them. |
| P05 | Mix same-source and different-source imports, changed docs plus signature, a reindent, a multiline literal edit, a blank-only gap and a wrapper with continuing children | One numbered import section with separate source counters. Correct change order, no separator-only noise or swallowed wrapper edits. `~` lines once, protected content as real edits. Compare exact canonical spans and both line-count policies. |
| P06 | Move, shorten, add, remove and duplicate docs and body comments. Include doc paragraphs with a blank line and `///` → `//!`. | Group before/after text once, removals first, with owner head and status. Marker-only changes do not produce content loss. Preserve exact marker edits in the diff. |
| P07 | Entity and file hunks, one-sided paths, pure move filter, color and paging in a terminal and redirected output | Check old/new paths, `@@` ranges, hunk labels, dimmed context and section numbering. Underline only `, 2` for `f(1)` → `f(1, 2)`, all of changed identifiers and `(crate)` on visibility loss. Ignore brace noise. Test Unicode boundaries, `NO_COLOR`, `TERM=dumb`, empty or missing pager and closed pipe. |
| P08 | Full, filtered and explicitly limited agent reports plus compact, pretty and self-contained JSON | Verify identical IDs and totals, valid source retrieval, clean stdout, all version fields and agreement with the complete inputs. Reject invalid selectors, ambiguous prefixes, filtered canonical JSON, corrupt references and unknown versions. |
| P09 | Run F07 through `diff -r feature --onto main` and explicit endpoints with and without `--out` | Compare IDs, dispositions, anchors and source with separate extraction and transport. Require successful preview with A open, exit 2 under `--require-complete`, and no implicit files. Reject `--no-verify` and `--exit-code`. |
| P10 | In competing F07 preview both deletion choices, save one and extend it with placement. For F09 supply a merged file for an overlapping edit. | Keeping T reports a reasoned drop. Accepting deletion shows the lost edit. Placement alone leaves deletion open. Verify merged bytes after changing the supplied file. Reject stale, duplicate and incompatible answers. |
| P11 | Move by bare, owner-qualified and path-qualified names. Repeat with duplicate names and multiple legal gaps. | Unique forms match precise locators. List ambiguous candidates without picking one. Ask for an anchor when needed. Leave source untouched. |
| P12 | Run `restore -r @ --only doc,comment` on two moved functions with losses, then select just one original name. Include a live body edit and a lost anchor. | Match explicit patch plans on the same live target. Report ready and blocked fragments together. Preserve the body edit, exclude the unselected owner and refuse partial publication. |

Parse emitted Markdown independently of the report builder. For F07 require exactly three operation headings in the full report. In the filtered report require just A, two omitted, three total, two ready, both mapped neighbors, the reason and both source lines. Ensure E has its before/after hunk and D its whole deleted line in the full view. Fetch every referenced payload through a fresh process, including binary data and missing final newline. Remove a blob, change the reason or delete a heading to demonstrate these checks fail even if snapshot expectations were updated.

For F07 and F16, disconnect all input trees after saving each plan. Using only the full agent report and referenced payloads, independently list incoming operations, affected target work, satisfied effects, material at risk and unanswered questions. Compare with fixture expectations. In F16 recover the target addition by its question reference and verify both anchors. Also run F07 with the edited call already present on T. The report must distinguish that satisfied edit from the ready deletion and pending addition. Require exit 0 for analysis without decisions and 2 with `--require-complete`.

Decode JSON into an independent versioned consumer. Rebuild the ownership layouts and compare source bytes from the self-contained representation after disconnecting original paths. Reject accidental ANSI, progress, diagnostics outside the JSON value and implicit raw newlines. Restrict normalization to temporary path prefixes, timestamps and test-only revision aliases. Map volatile identifiers bijectively. Test the actual stable IDs separately. Never sort renderer output in the test. CI must reject pending or changed snapshots.

## Write and history tests

| ID | Mutation | Independent check |
|---|---|---|
| V01 | Duplicate one ID while omitting another, forge a digest, drop without a reason, bind a decision to the wrong plan, select conflicting constraints or delete a chosen anchor | Reject before publication. A valid explicit drop remains distinct from preservation. An identity change invalidates dependent choices. |
| V02 | Alter a mode, link target or untouched byte in U, orphan one separator, authorize a competing merged fragment, invert against an edited result | Report the precise mismatch and distinguish a reviewed divergence from exact preservation. Reject stale inversion. Exact inversion recovers the complete target. |
| V03 | Inject failure at open, staging, write, verification, no-replace rename and receipt completion. Add an escaping link or create the destination during publication. | Pre-publication faults leave zero new output and no input mutation. Preserve an independently created destination. After publication recover only the exact verified tree's pending receipt. |
| L01 | Move a decorated Python function between modules, then change only indentation of a nested suite and a multiline string | Decorator follows its function. Preserve indentation exactly. Treat protected text as content. Block unsafe adjustment. No language-specific matcher changes. |

Build disposable Git and JJ repositories with fresh home, config and cache roots, fixed authors and timestamps, no inherited signing, no hooks and no network. Configure the process environment **before** repository creation. Record tool versions and original IDs. Run actual rebases, inspect both working-copy and stored state, and compare typed conflict terms directly. Require explicit tool availability in the pinned CI lane.

| ID | History | Acceptance |
|---|---|---|
| [J01](../spec/scenarios.md#j01) | Sibling split and incoming edit/remove/add, then real rebase | Recover E/D/A from the original parent and child even if one path conflicts. Verify exported replacement files and deletions. |
| [J02](../spec/scenarios.md#other-jj-histories) | Clean destination outside a conflict, unrelated target-only change and another conflict | Include destination, retain unrelated bytes and identical signed terms. |
| [J03](../spec/scenarios.md#other-jj-histories) | Partly resolved stored change with newer unsnapshotted workspace edit | Preserve or flag the manual change. Inspection changes neither the operation head nor live files. |
| [J04](../spec/scenarios.md#other-jj-histories) | Missing or multiple predecessors, absent side and multi-sided conflict | Reduced inventory or explicit provenance choice. No guessed history or native write. |
| [J05](../spec/scenarios.md#other-jj-histories) | Three linear revisions editing a body, adding a function, then documenting it | Compare every intermediate tree, parent, change ID, author and description. Force a stop on the second change and test valid and stale resume. Reject merge and divergent inputs. |
| [J06](../spec/scenarios.md#other-jj-histories) | Independent repository operation after planning or inside the transaction window | Compare to the independently advanced state. Reject stale application and retain workspace, bookmarks, unrelated history and conflict data. |
| [J07](../spec/scenarios.md#j07) | Rebase the F16 split onto the unsplit target | Inspect the original split and independent changes from the saved plan. Verify the exported overlay against F07’s placed tree after both decisions. |
| [J08](../spec/scenarios.md#other-jj-histories) | Compare `jj analyze -r @` with explicit analysis on J01, then repeat on J04 with missing or divergent lineage | Require identical recovered roles and operations on J01. On J04 show candidate evidence and explicit recovery arguments without saving a guessed plan. Check live files and operation head before and after. |

## Generated checks and evaluation

Use `proptest` with an independent source generator. Generate small nested declaration forests with private origin IDs. Apply edits to the model, then serialize independently. Require exact correspondence only when visible evidence distinguishes the entities. Require uncertainty for indistinguishable twins. Shrink failures, save the seed and promote reduced failures to named scenarios.

- Generate laminar layouts, crossing attachments, invalid syntax, UTF-8 boundaries and arbitrary gaps. Check exact reconstruction, one owner per byte, monotone local scripts, exact equal runs, identity on unchanged trees and reverse comparisons with fixed pairs.
- Compare the assignment solver's optimum with exhaustive enumeration of small partial matchings including unmatched choices. Check one-to-one constraints, zero-margin ties, near alternatives and the optimum after forbidding an edge.
- Permute enumeration and worker count, compare cached and uncached parses and rebind local IDs on shared blobs. Exercise stable identical files, an unrelated distinctive file and a new identical twin. Preserve unaffected results modulo local relabeling only while evidence is unchanged.
- Force large flat files, overfull postings, oversized components, exhausted refinement and bounded gap alignment. Require complete source, explicit degradation and no automatic action through uncertain evidence.
- Generate commuting disjoint edits, conflicting insertions, duplicate effects, exact inversion and untouched-path checks. Verify that view filtering changes neither the canonical result nor patch identity.

## Evaluation

- Keep synthetic, adversarial and independently annotated real refactors separate. Split development and evaluation by repository before tuning. Freeze grammar, matching, budget and attachment policies before measuring. Preserve input digests, versions, hardware, flags and seeds. Record uncertainty separately from manual confirmations.
- Report candidate recall before assignment, accepted-edge precision and recall, structural classification, required abstentions, automatic correctness per attempted action and automatic coverage per operation. Include numerators, denominators and N/A for empty denominators. Break out pure moves, edits, renames, split owners, repeated declarations and unresolved conflicts.
- Compare a full conflict and the agent report on identical cases. Ask reviewers to reconstruct all operations, recover fragments and name remaining choices. Measure omissions, wrong destinations, extra reads and report bytes. A smaller report that omits source fails.
- Benchmark everyday edits, repository splits, generated repetition, large flat files, partial syntax, warm and cold runs. Measure elapsed time by stage, peak memory, parse failures, cache hits, candidates, component sizes and fallback frequency. Compare raw and aligned churn. Vary name/path priors, structure, containment, retrieval, context and assignment independently. Set operational budgets from measured baselines.

## CI and reproduction

Run the [workspace tests](../../../README.md#build-and-test) from the repository root. [CI](../../../.github/workflows/ci.yml) runs nextest and doctests separately and freezes snapshots.

Once the scenario suites exist, check discovery and run the parser split through both suites.

```sh
cargo nextest list --locked -p reweave-tests
cargo nextest run --locked -p reweave-tests -E 'test(/parallel-add-remove/)'
```

Use `cargo insta review` only for intentional presentation changes.

On each change run fixture, consumer, negative, bounded property and pinned JJ smoke tests. Run byte-sensitive cases on Linux and Windows. Schedule larger generators, JJ version compatibility and real-workload measurements separately. Print case, stage, expected and actual IDs, evidence, original and target ranges and an exact reproduction command. Keep inventories, plans, result trees, seeds and output diffs in a private case-specific temporary directory outside version control.

Release gates on the curated suite are zero unaccounted or multiply owned bytes, wrong replays, forbidden automatic matches, missing operations or payloads, unsafe deletions, forced placements, stale writes, partial publication and unintended graph changes. Track matching quality and resource use separately. A low error rate cannot override a concrete violation.
