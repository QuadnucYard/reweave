# Product overview

[Design index](../README.md) · [CLI](cli.md) · [Acceptance scenarios](scenarios.md)

Reweave compares source trees across refactors and carries incoming edits onto a reorganized target. It exposes uncertain identity and placement decisions to the caller.

## User outcomes

- **Reviewer** — Follow an item across paths and owners, distinguish movement from edits, and recover exact deleted material even when the enclosing file disappeared.
- **Author** — Carry an incoming change to a reorganized target, choose a destination, verify the result, and selectively undo an accidental move or loss.
- **Agent or integration** — Use the report and its referenced payloads alone to reconstruct what changed, distinguish independent target work, inspect material at risk and identify open decisions. Analysis succeeds with semantic destinations undecided and no output tree. An agent may then submit decisions bound to the plan or verify a manual result.
- **Maintainer** — Explain a stored JJ conflict from the original change and check every rewritten revision in a stack.

## Following a change

| Comparison | Question |
|---|---|
| Original base **B** → incoming child **C** | What did the author change? |
| B → target **T** | Where did existing items go, and what changed independently? |
| T → proposed or observed result **U** | Which effects survived, and what else changed? |

Comparing C directly to T mixes the two histories. In the [parser split](scenarios.md#f07) a reviewer must be able to identify the edit, removal and addition and decide placement from the report alone. [JJ reconciliation](jujutsu.md) also accounts for work already present in a stored revision.

## Terms and invariants

A **snapshot** is an immutable inventory plus the original bytes in a declared scope. An **entity** is a declaration or container chosen by a language profile. A **continuation** is an inferred pairing across snapshots. It can be uncertain. A **fragment** is a contiguous range owned directly by an entity. A **gap** is the region between child placements, including the ends of a container. It can contain real code.

A **logical operation** describes an incoming change a person can review. It may own several low-level changes to fragments, child placements and file entries. A **patch** captures the original change. A **plan** describes its effects on one target. A **decision** resolves a specific question. A **receipt** records what actually happened.

## Requirement index

The requirements describe intended behavior across all planned releases. See the [scenarios](scenarios.md) for feature and JJ cases and the [test inventory](../implementation/testing.md#interface-and-projection-tests) for interface, verification and language checks. [Delivery coverage](../plan/milestones.md#coverage-and-release-controls) maps each ID to the development plan.

| ID | Required behavior | Specification | Example checks |
|---|---|---|---|
| R01 | Compare complete, independently supplied file, directory, in-memory, Git and JJ inputs. No rename history is required. Report scope, exclusions and unavailable inputs. Distinguish absence, empty files, type, executable mode, link target and opaque bytes. | [Review](review.md) | F08, F12, P01–P02 |
| R02 | Inspect a supported source file or tree down to core and full ranges, parent, owner hint, role, header, body, ordered layout, diagnostics and reconstruction. Preserve every byte exactly once, even on invalid input. | [Review](review.md) | F04, F12, P03 |
| R03 | Match globally, including partial splits, existing destinations, renamed owners and independently moving members. Expose alternatives, missing evidence, constraints, search limits and abstentions. | [Review](review.md) | F05–F06, F15 |
| R04 | Report move, rename, changed parent or owner, reorder and content edits independently. Count inherited movement separately. Explain splits, consolidation and retained originals with copies. | [Review](review.md) | F01, F03, F08 |
| R05 | Make every local edit available, including docs, attributes, ordinary comments, assertions, wrappers, imports, indentation, separators, residual code and entry metadata. Prove reconstruction and disjoint coverage on each side. | [Review](review.md) | F02, F17 |
| R06 | Offer entity, item-hunk and whole-file review, relocation maps, comment comparison, match evidence, statistics, filters, color, pager and compact or self-contained JSON. Filters cannot affect identity, coverage or saved operations. | [Review](review.md) | P05–P08 |
| R07 | Extract an immutable, reversible patch with stable operation IDs, exact source, placements, dependencies and ambiguity groups. Replay it offline against the exact base. | [Transport](transport.md) | F07, F12–F13 |
| R08 | Retarget without changing the incoming ledger. Protect target-only work. Distinguish ready, already satisfied and unresolved operations. Present exact competing inputs and the dependencies that block action. | [Transport](transport.md) | F07, F09, F16 |
| R09 | Explain a plan in terminal, agent Markdown and versioned JSON. Retrieve exact bytes by ID. Keep all totals and omitted counts under filtering. | [Transport](transport.md) | F07, F16, P08 |
| R10 | Accept explicit matches, placements, merged fragments and reasoned drops. Refuse stale or contradictory instructions. Permit an existing destination or a new file. | [Transport](transport.md) | F07, F16, V01 |
| R11 | Publish only a verified fresh tree. Preserve unrelated entries, audit original IDs and low-level effects, produce a receipt and support exact inversion. Independently assess any user-supplied result. | [Editing](editing.md) | V01–V03 |
| R12 | Move one function or method, reverse only location, or restore selected docs, comments, attributes and assertions at current anchors. Preserve intervening valid edits. | [Editing](editing.md) | F02, F10, F17 |
| R13 | Inspect stored JJ changes without moving or snapshotting a workspace. Recover original operations, identify unresolved provenance, preserve conflict terms and reconcile clean and manual work. | [JJ](jujutsu.md) | J01–J04, J07–J08 |
| R14 | Export a checked resolution and support native resolution only for proven transaction capabilities. Verify every rewritten change of a linear stack and stop safely at a conflict. | [JJ](jujutsu.md) | J05–J07 |
| R15 | Apply consistent comparison and source accounting across languages (Rust, JavaScript/JSX, TypeScript/TSX, Python and Typst). Preserve wrappers such as decorators, exports and `#` code prefixes, indentation and protected text. Unknown languages retain exact source. | [Review](review.md) | L01, F12 |
| R16 | Keep results deterministic and local. Bound expensive matching, report degradation and prevent unsafe writes, lost payloads and hidden input mutation. | [Guarantees](#shared-guarantees) | F05, F12–F13, J06 |
| R17 | Preview transport, moves, selective recovery and stored JJ conflicts directly from the terminal. Support explicit placement and content decisions without hand-editing artifacts. | [CLI](cli.md) | P09–P12, J08 |

## Shared guarantees

- **Preview.** [Everyday commands](cli.md#everyday-commands) work without intermediate files. Saving a plan or answer is explicit. Application requires a separate command.
- **Evidence.** Preserve the original source within the selected scope. Report ambiguity, incomplete searches and parser limitations. Give the same result for the same inputs and policies regardless of enumeration order. Resource limits can reduce confidence and must remain visible.
- **Scope.** All operations are local. Inspection cannot create a VCS snapshot. Keep output trees and saved artifacts outside the inputs. Only a supported, explicitly requested JJ history update may modify stored revisions.
- **Completion.** Open questions are a successful analysis result. They block publication. See [exit statuses](cli.md#exit-contract) for failure and completeness checks.
- **Authorization.** Choosing a match can change the patch or target mapping and invalidates affected decisions. Choosing a destination retains the original operation ID. Every completed application accounts for each original ID exactly once as applied, independently satisfied or explicitly dropped with a reason. Each low-level effect also needs evidence. A drop is never reported as preserved.

## Limits

Reweave verifies source effects within a recorded scope. Arbitrary snapshots cannot prove historical identity or semantic equivalence. A syntactically valid relocation can break visibility, module registration, imports, types or callers. Report follow-up work. Never run a repository's build scripts or rewrite references implicitly.

Single-item moves initially cover Rust functions and methods. Moving other declarations such as structs, enums, traits, impl blocks, constants and nested modules is a future extension. Recognition in a diff alone provides no authority to move an item.

The initial write path creates a separate tree. In-place editing, Git history writes, automatic module design, general extraction or inlining recognition, cross-language identity, a GUI and unrestricted grammar plugins are outside this delivery. A new helper still appears as an addition and its caller's edits remain visible.
