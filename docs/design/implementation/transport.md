# Patch extraction and target planning

**Proposed implementation** · [Requirements R07–R10, R16–R17](../spec/overview.md#requirement-index) · [Design decisions](../plan/decisions.md)

The [decision table](../spec/transport.md#when-a-decision-is-required) defines the expected outcomes. Use the [comparison engine](comparison.md) to establish B → C and B → T independently, and the [artifact design](artifacts.md) for persistent identity.

## Extract and replay

```rust
struct Operation {
    id: OpId, kind: Kind, origin: Origin,
    before: Vec<SourceRef>, after: Vec<SourceRef>,
    placement: Option<PlacementChange>, effects: Vec<EffectId>,
    requires: Vec<OpId>, uncertainty: Option<GroupId>,
}
enum Kind { Edit, Add, Remove, Relocate, Reorder, Residual, Entry }
enum Effect {
    Splice { old: Vec<SourceRef>, new: Vec<SourceRef> },
    Slot { before: Option<Slot>, after: Option<Slot> },
    Entry { path: RepoPath, before: Option<EntryMeta>, after: Option<EntryMeta> },
}
struct Slot { parent: Locator, left: Option<Locator>, right: Option<Locator>, rank: u32 }
```

A locator can address an existing item, a file root or the planned result of an operation. A null neighbor denotes a boundary only when the corresponding start or end was observed. Distinguish a missing anchor from a real boundary.

1. Build a verified B/C diff. Every file has a nested layout of directly owned ranges and child slots. Primary pairs are one-to-one. Continuing children are compared independently, even when their parent disappears. Compare equal, delete, insert and indentation runs with their exact old and new spans.
2. Lower direct modifications, including a rename, into item edits. Keep independent positioning changes separately selectable. Group an added or removed subtree into one operation when all its children share that fate. Retain child operations for continuing descendants. File metadata and detached gaps have their own effects.
3. Attach necessary separators and unambiguous file scaffolding to their causal operation. Give each changed source, slot or inventory effect exactly one owner. For shared effects record one owner and dependent users, then account for the effect once in a common execution group. Preserve uncertain residual changes as independent operations. Display contexts can overlap without becoming additional edits.
4. Record one-sided edits for uncertain pairs with an ambiguity group. Store the plausible identities and the possibility of separate removal and addition. These records give exact replay, while target execution requires the question to be resolved.
5. Build a replay recipe from entry deltas and C's ordered layout. Reconstruct each leaf from old equal runs and incoming insertions or exact indentation replacements. Check deleted preimages, expand child slots once, and include every file, empty entry, link and mode. Assemble output from the recipe. Reading the complete saved C as the output would make this test vacuous.
6. Compare the reconstructed inventory and each byte with the independently captured C. Reverse the recipe against exact C and recover B. Validate both accounting sweeps, placement multiplicity and correspondence endpoints. Refuse export on inconsistency. Replay on B can succeed even when target placement is uncertain.

## Target planner

```rust
enum Disposition {
    Ready { guards: Vec<Guard>, proposed: Vec<EffectId> },
    NeedsDecision { reasons: Vec<Reason>, choices: Vec<Choice>, blocked_by: Vec<OpId> },
    Satisfied { proof: Vec<EvidenceRef> },
}
struct PlanRow { operation: OpId, state: Disposition, evidence: Vec<EvidenceRef> }
```

The planner checks for duplicate operation IDs **before** constructing maps. The three disjoint disposition sets must cover all incoming IDs. A row needs evidence for identity, applicable content, placement and scope. Keep the target change and original payload available even when a row is blocked.

1. Compute global B → T evidence with the same base identity, including unchanged files needed for duplicate search. Accept strong or explicitly confirmed identity. Preserve budget limitations and ambiguity groups from both comparisons.
2. For an existing item project its B references through that mapping. Compare base-local B → C and B → T scripts. For a new item map its parent and nearest surviving neighbors through C → B → T. Keep all plausible destinations, with conflicting evidence labeled.
3. Apply the decision table linked above. Missing capability, uncertain correspondence or a failed precondition takes precedence over an otherwise automatic result. Apply policy only to the operation in question.
4. Build dependencies and solve the final layout. Propagate blocked requirements, then validate the entire disposition partition. Recompute affected rows and the whole set of guards after a decision.

### Three-way composition

Express each replacement as `(base range, old hash, replacement bytes)` in one direct region. Recover base coordinates through equal runs, splitting only at verified boundaries. Disjoint nonempty edits commute. Coalesce byte-identical replacements of the same interval. Distinct insertions at one offset or an insertion inside a replaced region conflict. At an endpoint require an unambiguous side and preserved anchor. Treat overlapping deletions and edits conservatively. Never splice through a child slot, a protected literal or a broken parse boundary.

For `fn f(){a();b();}` let C change `a()` to `x()` and T change `b()` to `y()`. The composed result is `fn f(){x();y();}` at T's current path. If T also changed `a()` to `z()`, expose all three calls. If T changed it to `x()`, keep the one existing effect. Reparse the result and check owner, kind, separators and untouched bytes. Flag semantic follow-up even for disjoint edits.

### Dependencies and choices

Create the final parent before inserting its children. Evacuate continuing children before deleting a container. Project all child slots before emitting any physical replacement. If a selected anchor is being removed, resolve a unique surviving gap using the other constraints or reopen placement. Collapse operations sharing a separator into a common group. An atomic permutation may be representable as one layout rewrite. Reject remaining dependency cycles, competing destinations, duplicate names, inconsistent scope and overlapping writes.

For an incoming split ([F16](../spec/scenarios.md#f16)), bind each target-only child’s placement question to the container removal and the child’s target locator. Keep the child outside the incoming operation count. Allow separate answers for multiple children. For a destination created by the split, bind the gap to the planned file creation and surviving sibling operations. Validate it again after decisions. Guard each transfer against the current target bytes and verify its final placement and multiplicity. To retain a target deletion, explicitly drop the corresponding move with a reason and recompute the remaining layout, including file creation and removal effects.

Answer each question at most once. Do not infer approval of a dependent deletion or a missing sibling. Validate selectors against the bound plan, expand prefixes to full IDs and store durable locators. A placement decision can resolve a whole execution group but cannot dismiss an unrelated conflict. Recheck the plan digest at apply time.

### Validation

Use [F07](../spec/scenarios.md#f07) to check that removing the right-hand anchor and placing the addition after E can share a final gap. The two operations keep independent IDs and evidence. Retarget the same patch onto the competing deletion variant and verify that placement cannot authorize removal.
