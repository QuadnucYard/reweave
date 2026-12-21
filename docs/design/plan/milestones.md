# Development milestones

[Design index](../README.md) · [Requirements](../spec/overview.md#requirement-index) · [Decisions](decisions.md)

The sequence below is a proposed breakdown of work. The specification defines intended behavior regardless of scheduling. Each milestone retains earlier guarantees. Checks describe evidence to collect before release.

## Outcome and scope

Port the existing two-tree source comparison functionality into Reweave and rebuild its history as a sequence of independently verified changes. Preserve the review experience. Extend it to recover and safely carry an incoming change across repository reorganizations.

Given an original parent **B**, incoming child **C** and reorganized target **T**, extract B → C once and independently map B → T. A reviewer needs to know which declarations continued, exactly which source was changed or lost, and which choices still need judgment. Later, publish a checked result **U** and reconcile stored JJ conflicts **R** without discarding clean or manual work.

**First usable release — M0 through M3.** Command-line review, exact patch extraction, read-only transport, complete terminal and agent reports, machine-readable plans and raw retrieval. Release this as soon as all analysis gates pass. History writes and application are separate deliveries.

| Gate | What becomes usable | What proves it |
|---|---|---|
| M0–M1 | Immutable input and Rust inspection | Exact reconstruction, including malformed source and links |
| M2 | Two-tree review and reusable patch | Cross-file movement with local edits and exact offline replay |
| M3 | First read-only transport release | The reviewer can recover all three operations and answer the placement question using the report alone |
| M4 | Checked output, independent verification and inversion | Both placements work. Missing docs, duplicates and stale inputs fail. |
| M5 | Move one item or restore selected losses | Returning a function to its old location retains its current body |
| M6 | JJ conflict inspection, resolution export and guarded application | A real rebase retains unrelated work and history |
| M7 | Linear stack replay and Python validation | Each revision is correct and decorators survive comparison |

The running example is [F07](../spec/scenarios.md#f07). Use its operation labels E, D and A, both verified results and the competing deletion variant throughout. The [test harness](../implementation/testing.md#f07-fixture) defines how to exercise the scenario.

## Development workflow

- Rebuild the port as fresh Reweave commits organized by behavior. Introduce final package names when each package becomes useful. Include source, configuration, tests, fixtures and necessary dependency locks with the behavior they support. Retain required attribution. Do not import an entire implementation as one commit or recreate superseded command interfaces just to remove them later.
- Each numbered row below is a proposed coherent commit. Verify the focused acceptance case and all enabled gates, then commit that unit before advancing. Use the [workspace checks and scenario discovery commands](../implementation/testing.md#ci-and-reproduction) as each suite becomes available. Split independently risky work further when needed. Keep intermediate builds working and incomplete write paths inaccessible. Never defer all tests or all commits to the end.
- Port applicable unit and integration tests alongside their behavior. Preserve independent expected results. For a defect first reproduce the specified wrong behavior, then run the identical check after repair. Compile failures or absent test discovery cannot prove a regression.
- The workspace must build and test without access to another checkout, an installed predecessor, private fixture paths or network services at runtime. Store first-party queries, scenarios, expected trees and regression tests locally. No generated debug data or executable build output belongs in history.
- If evidence changes the sequence, record the reason, revise the remaining boundaries, and retain independent checks. Resolve any changed user-facing decision before dependent work. Keep verified earlier commits usable. On failure disable the affected capability or return to the last verified boundary without rewriting unrelated work.

### How to read the sequence

M0–M3 are immediate prerequisites for the reviewer outcome. M4–M7 are required later. The proposed order follows the dependencies within each milestone. Each check below describes planned evidence. High confidence indicates an established algorithm or directly checkable contract. Medium indicates a material integration or policy risk. Low means an investigation must establish feasibility before enabling the dependent behavior.

## M0 · Reproducible trees and oracles

**Priority** Immediate. Without independently verified inputs the engine can pass by reproducing its own omissions. Start the unpublished test package before the engine.

| Commit | Work and boundary | Acceptance check | Confidence |
|---|---|---|---|
| 00.1 | Bootstrap Cargo workspace, locking, formatting and `reweave-tests`. Add the parser-split inputs, both complete expected trees, strict TOML case decoding and file discovery. | Discover exactly one case per enabled scenario suite. Reject unknown fields, duplicate labels, stale selectors, inconsistent partitions and missing paths. | High · fixed data and schema |
| 00.2 | Add independent filesystem materializer and tree comparator, byte-safe checkout rules and temporary artifact handling. | Remove the doc, add an extra file, omit an empty file, flip a mode and change a link target separately. Require exact path and first differing byte or metadata. | High · literal oracle |
| 00.3 | Introduce `reweave-model` snapshots, scoped entry maps, local IDs, digests, memory inputs and immutable byte buffers. | Same logical tree in reverse order has identical identity. Missing, zero-length, binary, link and executable entries remain distinct. | High · finite inventory |
| 00.4 | Add file and directory readers in `reweave-cli` with scope exclusions, no-follow traversal, change detection and explicit capture errors. | Compare live capture with the independent inventory. Force concurrent change, oversized bytes, path aliases and unreadable input. Never certify missing bytes. | Medium · platform-specific behavior |

## M1 · Inspect Rust and prove source ownership

**Priority** Immediate after M0. A reliable boundary is needed before a move or comment loss can be explained.

| Commit | Work and boundary | Acceptance check | Confidence |
|---|---|---|---|
| 01.1 | Construct file roots, nested fragment and child layouts, interval verifier and opaque roots. Introduce `inspect` text and JSON through the CLI. | Reconstruct empty, binary, CRLF, BOM, invalid UTF-8 and missing-final-LF cases. Reject injected crossings, holes, repeated child slots and zero-width ownership. | High · byte equality |
| 01.2 | Introduce `reweave-parse` with pinned grammar, typed profiles and per-match captures. Extract functions, methods, modules, impls, traits, types, variants, fields, bindings, imports and macros. | Inspect named fields nested in variants and parent-local associated items. Reject invalid captures. Retain malformed regions and unmatched wrappers. | Medium · grammar coverage |
| 01.3 | Add attachment, leading indentation, token and protected-range rules. Group contiguous imports by source. | Outer docs and attributes follow their item. Inner docs stay on the container. Full body comments, detached TODOs, same-line comments and split import groups reconstruct exactly. | Medium · ambiguous trivia |
| 01.4 | Reuse parsed features by blob and profile, rebind local IDs, parallelize independent files and release parser state. | Compare warm, cold and permuted extraction, repeated blobs at different paths and a profile-key change. Check opaque stable review and forced expansion separately. | High · compare against serial extraction |

## M2 · Global comparison, review and extraction

**Priority** Immediate after M1. The two-tree port is complete at this gate. Keep review-quality tentative matches separate from identities usable for writing.

| Commit | Work and boundary | Acceptance check | Confidence |
|---|---|---|---|
| 02.1 | Add `reweave-engine` features, bidirectional candidate postings, compatible roles and explicit constraints. Start with exact spans, name-erased headers, token triples, member summaries and rare identifiers. | Retrieve a moved and edited function in an existing file and a renamed struct. Reject incompatible languages and contradictory pairs. Measure candidate recall before assignment. | Medium · feature discrimination |
| 02.2 | Implement sparse partial assignment with unmatched choices, deterministic ordering, confidence, margins and budget diagnostics. | Compare tiny graphs to exhaustive enumeration. Retain supported originals with copies. Abstain on genuine ties, including byte-identical twins and truncated buckets. | Medium · component sizes and ambiguity |
| 02.3 | Refine owner context once, match associated members under mapped parents and recover distinctive fields across types. | Split a renamed impl, move a field from Alpha to Beta, edit visibility, swap names and replace an item at its old path. No confirmation through context alone. | Medium · avoid circular evidence |
| 02.4 | Derive independent structural facts, root alignment, LIS ordering, inherited movement, split and consolidation summaries. | Move a parent, edit a child and reorder variants. Count explicit moves once. A retained source file can still split. Preserve all actual old and new positions. | High · deterministic sequence checks |
| 02.5 | Implement child-aware comparisons and exact scripts with bounded gap alignment. Verify inventory, ownership, edit consumption, equal runs and child placement. | Replay unchanged, moved, added and deleted items with continuing descendants in unmatched parents. Fail when a residual is omitted or a gap crosses a child. | Medium · boundary alignment |
| 02.6 | Refine attachments, headers, bodies, indentation and token ranges. Add the combined parser regression. | Rename Parser to Cursor, split three methods, add a helper, remove a method, reverse enum variants and expose removed doc, attribute, brace check and assertion. Preserve multiline string whitespace. | Medium · simultaneous changes |
| 02.7 | Introduce `reweave-report` and wire `diff -f/-t`, entity and raw file views, strict review, match evidence, structural and churn statistics. | A pure move is one continuation. Preserve raw paths, unmatched wrappers, import groups and detached edits. Mode-only, empty-file and blank-only changes must remain detectable. | High · concrete output cases |
| 02.8 | Add item-aware unified hunks, filtering, section numbers, token-level underlines, indentation markers, color and pager controls. | Check one-sided and moved paths, `@@` ranges, mixed reindent, Unicode, significant parentheses, hidden pure moves and a closed pager. No changed declarations disappear. | High · isolated render checks |
| 02.9 | Add relocation maps and full grouped comment comparison with owner heads and statuses. | Check destination/source groups, partially shortened docs, shifted copies, body comments, blank-separated doc paragraphs and deleted owners. Preserve exact marker changes. | Medium · normalized duplicate groups |
| 02.10 | Stream versioned compact and pretty JSON with self-contained text or binary data. Finish difference exit mode, diagnostic verification switch and output isolation. | Independently decode both forms and rebuild sources. Machine output has no pager or ANSI. Difference status detects a mode or empty addition. Unverified review cannot create executable artifacts. | High · consumer oracle |
| 02.11 | Support revision pairs, single-parent `-r`, repository selection `-R`, mixed paths and Git batch blob reads. | Root, merge error, duplicate blob IDs, symlinks, nested invocation and external repository selection produce exact inventories. | Medium · provider and platform fidelity |
| 02.12 | Add pinned read-only JJ endpoint capture for ordinary revision comparison. Share Git-backed objects when proven and bound fallback workers. | A stored revision read preserves workspace state, modes and paths. Prove relative store discovery. Unsupported conflict shapes receive an explicit limitation. | Medium · version-specific adapter |
| 02.13 | Lower verified comparisons to logical operations, dependent effects and stable IDs. Capture independent residuals and grouped uncertain identities. | The parser split gives exactly E/D/A from B → C, no slot-based rename. Four losses within a moved function remain independently selectable. | Medium · grouping and separators |
| 02.14 | Save versioned portable bundles, load in a fresh process and prove forward and inverse replay. | Remove access to source directories. Reconstruct the complete child and recover the parent. Reject corrupt blobs, overlapping references, duplicate IDs, unknown major versions and mismatched thin bases. | High · direct tree comparison |

**Parallel investigation J0.** Start after 02.1 on isolated JJ histories. Probe one-operation reads, signed terms with absence, predecessor lookup and checked write support. Save versioned capability evidence. Use the CLI where the tests prove fidelity. Isolate missing capabilities behind a pinned native adapter. Confidence is low for native transactions until concurrent-operation tests pass. The read-only directory workflow does not depend on native writes.

## M3 · First useful release

**Priority** Immediate after M2. The release lets a reviewer answer the placement question without reading a whole conflicted file.

| Commit | Work and boundary | Acceptance check | Confidence |
|---|---|---|---|
| 03.1 | Implement `transport` using B as pivot, strict target mapping and per-operation dispositions. Guard removals, positive absence and satisfied effects. | Unchanged moved deletion is ready. Edited deletion is open. A failed search cannot establish absence. All three original IDs occur once. | Medium · evidence sufficiency |
| 03.2 | Compose disjoint local changes, distinguish overlapping edits and compute placements from parent and surviving neighbors. Build dependencies and re-evaluate final gaps. | Coalesce identical changes, merge two disjoint edits, expose competing insertions and location conflicts. Check both split directions. F16 blocks removal of the old file and resurrection of the deleted item until separately resolved. | Medium · coordinate mapping |
| 03.3 | Add `diff --onto` with optional plan output. Deliver `explain` in terminal, Markdown and JSON, `show --raw`, unresolved filtering and completion exit handling. | Full output contains E, D and A once. Filtered output lists only A with both anchors, 3 total, 2 ready. Retrieve its exact 68 bytes. Explain F16 offline. Test binary, fences and control characters. | High · independent output checks |
| 03.4 | Freeze the evaluation policy, run end-to-end analysis and negative consumer checks with artifact serialization and read-only guards. | Repeat on reversed enumeration. Require stable IDs, no source or VCS mutation and a verified baseline for the next release. Publish measured limitations and JJ read capabilities. | Medium · integrated release evidence |

**Release boundary.** Ship review, inspection, extraction, transport and reporting. No application command can publish an unresolved or unchecked tree.

## M4 · Resolve, verify and publish

**Priority** Required after M3. Keep the writer unavailable until the verifier and publication checks exist. An analysis finding the right declaration is insufficient authority to modify it.

| Commit | Work and boundary | Acceptance check | Confidence |
|---|---|---|---|
| 04.1 | Add `resolve` and `place` previews and combine saved answers. Bind answers to the plan digest. Support original and target match constraints, placements, explicit replacements and reasoned drops. Recompute dependent rows. | Reject stale IDs, duplicate answers and unexplained omissions. Original rematching regenerates a patch. Target rematching invalidates dependent decisions. | Medium · identity lifecycle |
| 04.2 | Prepare the final layout, evaluate parent and gap guards, group shared separators and lower disjoint edits against one immutable target. | Generate both parser outputs in memory. Reject missing parents, cycles, collisions and invalidated anchors. A new file carries a module follow-up. | Medium · interacting placements |
| 04.3 | Add independent `verify` for observed T → U with per-operation predicates, exact source witnesses, multiplicity and untouched regions. | Detect missing doc, wrong body, duplicated A, resurrected D, unrelated path edit, substituted ID and unexpected mode without trusting a receipt. | Medium · distinct manual resolutions |
| 04.4 | Stage outside inputs, recapture, reparse and publish with no replacement. Expose `apply` only after audit. Emit a recoverable receipt with inverse evidence. | Missing decision exits 2 with no output. Check both complete trees. Inject failed staging, path escape, stale target, competing destination and interrupted receipt handling. | Medium · platform publication guarantees |
| 04.5 | Enable `invert` against the exact observed output. Validate authorized replacements, satisfied effects and dropped operations separately. | Restore T including empty files, modes and links. Reject stale inverses. Never count a drop as preserved or allow an unrelated change. | High · exact target oracle |

## M5 · Move and selectively restore

**Priority** Required after M4. Use the checked planner and executor with a smaller explicit intent ledger. The ability to return an item without losing newer edits is the critical distinction from transaction inversion.

| Commit | Work and boundary | Acceptance check | Confidence |
|---|---|---|---|
| 05.1 | Resolve short and qualified selectors and plan a move across compatible parents with guarded gap repair. | Move a function and a method with attached source. Reject repeated impls, incompatible receivers, collisions and ambiguous comments. | Medium · owner and insertion policy |
| 05.2 | Add location-only recovery through the original parent and surviving neighbors. | Move a renamed and edited function back, retaining its current content. Missing parent or split continuation stays pending. | Medium · original gap recovery |
| 05.3 | Support `restore -r` for one item or the whole change. Restore selected docs and comments at verified current anchors. | Recover only two selected losses while retaining a faster call and the missing attribute and assertion. Restore one missing line in F17. Shifted comments, changed owners and lost anchors cannot cause duplication. | Medium · interior statement identity |
| 05.4 | Add explicit attribute and assertion selection with exact original fragments and scope checks. | Restore each separately. Reject changed conditional scope. Reusing a transaction is stale and recomputing on a repaired tree finds no missing selected fragment. | Medium · scope compatibility |

## M6 · JJ recovery and assisted resolution

**Priority** Required later. Begin analysis after M3 and J0. Export and application depend on M4. This work can proceed independently of selective restoration.

| Commit | Work and boundary | Acceptance check | Confidence |
|---|---|---|---|
| 06.1 | Capture explicit B/C/T/R at a recorded operation. Store typed conflict terms, absent entries and clean files. Run `jj analyze` without snapshotting. | Real rebase produces the original E/D/A even when conflict paths differ. Preserve operation head and unsnapshotted files. | Medium · adapter fidelity |
| 06.2 | Add `jj analyze -r`. Recover predecessors and original parent/child pairs with ancestry and direction checks. Expose reduced inventory and ambiguity. | Missing predecessor, divergent candidates and multi-sided terms cannot trigger automatic application. Missing requested input is an error. | Low · historical data availability |
| 06.3 | Reconcile against R and export verified replacement files and explicit deletions for a supported two-sided conflict. | Honor a clean destination outside the conflict. Preserve unrelated terms, target-only edits and prior manual resolutions or request review. | Medium · partial resolutions |
| 06.4 | Prove a transaction can guard operation, revision, workspace, entries and allowable graph effects. Test stale and concurrent updates before enabling writes. | Advance history at each critical boundary. Reject the stale action without overwriting independent changes. Record unsupported backends explicitly. | Low · concurrency guarantees require evidence |
| 06.5 | Enable explicit native application only for validated backends. Compare actual graph and tree after commit. | Verify parent, change ID, description, author, bookmarks, untouched revisions and workspace state. Report any post-commit mismatch with recovery IDs. | Medium after 06.4 · graph integration |

When a capability cannot be proven, retain the tested export path, record the gap and keep native completion open. Do not simulate a transaction with unguarded sequential CLI writes.

## M7 · Stack replay and a second language

**Priority** Required later. Integrate after M5 and M6. Stack application needs guarded single-revision writes. Language validation uses the common source model and can be checked independently of history.

| Commit | Work and boundary | Acceptance check | Confidence |
|---|---|---|---|
| 07.1 | Capture the original linear chain, validate ancestry and replay each original parent/child patch onto its verified rewritten parent. | A three-change stack has correct intermediate bodies, additions and docs as well as final tree, metadata and parent links. Reject merges and divergence. | Medium · cumulative dependencies |
| 07.2 | Checkpoint the verified mapping and implement stop and resume. | Force an unresolved placement in change two. Change three stays untouched. Resume after resolution and reject changed checkpoints or parents. | Medium · state validation |
| 07.3 | Add Python grammar, profile, decorators, class containment, protected strings and indentation-aware capabilities. | A decorated function moves with its wrapper. Reparse a valid adjustment, reject an ambiguous suite and preserve exact bytes on fallback. No Python branches in generic matching. | Medium · profile expressiveness |

## Coverage and release controls

Map the [requirements](../spec/overview.md#requirement-index) to the [acceptance scenarios](../spec/scenarios.md) and [test inventory](../implementation/testing.md#regression-inventory). Run the independent checks against the public APIs and the built CLI. Keep fixture IDs stable for automation.

| Requirement | Commits | Acceptance set |
|---|---|---|
| R01 · scoped snapshots and providers | 00.2–00.4, 02.11–02.12, 06.1 | F08 inventory, F12 byte fidelity, P01–P02 endpoints, J01 |
| R02 · inspectable ownership | 01.1–01.4 | F04 wrappers, F12 fallback, P03 inspect |
| R03 · global identity and uncertainty | 02.1–02.3, 04.1 | F01 moves, F04–F06 split impls, twins and replacement, F15 combined refactor, P04 members |
| R04 · structural facts and aggregates | 02.4 | F01, F03–F08, F15 including inherited moves and reorder |
| R05 · exact local change coverage | 02.5–02.6 | F02–F04, F08, F12, F15, P05 exact regions |
| R06 · two-tree review | 02.7–02.12 | P01–P08 provider, inspection, comment, hunk, pager and JSON contracts |
| R07 · portable replay | 02.13–02.14 | F02, F07, F08, F12, F13 corrupt bundle |
| R08 · safe target planning | 03.1–03.2 | F05–F09, F15 and F16 including both split directions |
| R09 · complete decision reports | 03.3–03.4 | F07 and F16 offline reports, P06–P08 payload recovery |
| R10 · bound decisions | 04.1–04.2 | F07, F09, F13, F14 new file, F16 independent answers and V01 invalid answers |
| R11 · checked output and inversion | 04.3–04.5 | F07, F12–F14, F16, V01–V03 mutation, stale inverse and interrupted publication |
| R12 · selective actions | 05.1–05.4 | F02, F04, F10 location, F11 missing comment anchors, F17 partial loss |
| R13 · history recovery | J0, 06.1–06.3 | J01–J04 and J07–J08 rebase, clean destination, manual work and missing history |
| R14 · resolution and replay | 06.3–06.5, 07.1–07.2 | J01–J07 including J05 stack and J06 concurrent operation |
| R15 · language portability | 01.2, 07.3 | F12, L01 decorated Python |
| R16 · deterministic operation and safe failure | All milestones | F05, F12, F13, P08, V03, J06, generated order and resource-limit tests |
| R17 · direct terminal workflows | 03.3, 04.1, 05.1–05.3, 06.2 | P09 transport, P10 decisions, P11 selectors, P12 revision recovery, J08 JJ discovery |

Run formatting, lint, workspace tests, doctests, fixture discovery, bounded generated cases and pinned VCS smoke histories on each applicable change. Include Linux and Windows byte-sensitive cases. Report unavailable platform capabilities separately. Fail the relevant release for any missing or repeated source, wrong replay, forbidden match, unsafe automatic outcome, missing payload, unreported decision, stale write, partial publication or unauthorized graph change.

## Rollout

Use the [evaluation plan](../implementation/testing.md#evaluation) for accuracy and performance measurements. See [decisions and open investigations](decisions.md) for criteria that could change the sequence.

- Release read-only functionality first. Keep decision and write commands gated until the corresponding checks pass. On format changes reject unsupported versions and regenerate from immutable inputs. Do not silently migrate old decisions. Reassess a regression against the preceding verified release and keep an unsafe writer disabled until reproduced and fixed.
