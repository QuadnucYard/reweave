# Design decisions and open questions

[Design index](../README.md) · [Milestones](milestones.md) · [Requirements](../spec/overview.md#requirement-index)

Accepted product behavior is defined in the specification. The implementation documents record proposed approaches unless a technical constraint is explicitly accepted here. Experiments need measurements. Open questions need evidence before selecting an approach. Deferred work has a trigger for reconsideration.

## Product decisions

| Status | Decision | Consequence |
|---|---|---|
| Accepted | [Analysis stands alone](../spec/transport.md) | An agent can inspect all incoming operations and unanswered questions without applying a result. |
| Accepted | [Semantic limits](../spec/overview.md#limits) | Ask for placement when the evidence is ambiguous. Report follow-up work on callers and module registration. |
| Accepted | [Selective recovery](../spec/editing.md) | Undo location independently from restoring lost fragments. Preserve subsequent edits. |
| Accepted | [Preview and publication](../spec/cli.md#everyday-commands) | Saving a plan and applying it are separate actions. Publish to a fresh tree. |
| Accepted | [JJ capabilities](../spec/jujutsu.md) | Inspection and export remain useful independently. Native writes require a proven checked transaction. |

## Technical decisions

| Status | Approach | Evidence or dependency |
|---|---|---|
| Accepted | Standalone Rust workspace with first-party profiles and tests. Port behavior into fresh, independently tested changes. | Clean build and review coverage through M2. |
| Accepted | Exact ownership and independent global matching across snapshots. Share one accounting engine across declarative language profiles. | Reconstruction, forbidden pair, duplicate and cross-profile tests. |
| Proposed | [Sparse assignment and one refinement](../implementation/comparison.md#correspondence) | Check tiny exact cases and the development corpus before M3. |
| Experimental | [Matching weights](../implementation/comparison.md#experimental-weights), candidate limits and solver crossover | Calibrate on development data and freeze before held-out evaluation. |
| Proposed | Conservative attachment and explicit gap edits | Test ambiguous Rust insertions before writes and Python indentation in M7. |
| Open | [Publication](../implementation/editing.md#stage-and-publish) support on each platform | Demonstrate no replacement, interruption recovery and a recoverable receipt before M4. |
| Open | [JJ adapter](../implementation/jujutsu.md) selection | Probe subprocess fidelity in J0. Isolate missing capabilities in a pinned native adapter if necessary. Verify concurrent updates in 06.4. |

## Deferred capabilities and reconsideration triggers

| Capability | Boundary retained now | Reconsider when |
|---|---|---|
| TypeScript and Go | Profiles own wrappers, grouped declarations, receiver hints and protected tokens. | Python proves the shared profile boundary. Validate exported or variable-bound functions, Go receivers and grouped specs before advertising support. |
| General extraction, inlining and fragment copies | Explanatory relations can annotate exact primary comparisons without consuming source. | A labeled corpus distinguishes real transfer from boilerplate and tests preserve exclusive ownership. |
| Compiler-assisted imports, references and module design | Verification records follow-up diagnostics and unresolved scope. | A specific language integration can validate binding changes and callers independently. |
| GUI and incremental navigation | Stable report records retain IDs, evidence and retrievable source. | Repeated review tasks demonstrate the need for interactive navigation or rematching. |
| Persistent caches and approximate retrieval | Rebindable content features and measured candidate recall. | Profiling identifies repeated extraction or retrieval as the bottleneck. Verify cold and warm equivalence or expose approximation explicitly. |
| In-place writes and nonlinear history | Separate staging and guarded history transactions. | Recovery after injected interruption and semantics for every affected parent, descendant and workspace are demonstrated. |

The hard problem is underdetermined identity and intent. A guarantee of exact bytes cannot solve it. The port also has integration risks where opaque fast paths, inferred root pairings and display-only normalization can hide evidence. Address these at capture, matching and verification boundaries. Keep new abstractions limited to those required by an exercised capability.
