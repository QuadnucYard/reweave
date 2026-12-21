# Execution, verification and recovery

**Proposed implementation** · [Requirements R10–R12, R16](../spec/overview.md#requirement-index) · [Design decisions](../plan/decisions.md)

The [editing specification](../spec/editing.md) defines selective recovery, publication and verification. A [resolved plan](transport.md) supplies the authorized changes. Use the [artifact bindings](artifacts.md) to check all inputs again before execution.

## Shared execution path

The engine prepares values in memory. The CLI owns filesystem access and publication. Transport, single-item moves, restoration and inversion share one executor. No command edits the original directory in place.

```rust
struct Replacement {
    path: RepoPath, range: Range<u64>, old_hash: Digest,
    replacement: BlobSlice, origins: Vec<EffectId>, kind: EditKind,
}
enum EditKind { Source, Detach, Insert, Separator, Indentation, Resolution }
struct EntryWrite { path: RepoPath, expected: Option<Entry>, result: Option<Entry> }
struct Candidate {
    base: TreeDigest, entries: Vec<EntryWrite>, changes: Vec<Replacement>,
    output: Snapshot, checks: Vec<EffectPredicate>, inverse: Inverse,
}
enum Outcome { Applied(Evidence), Satisfied(Evidence), Dropped(Reason) }
struct Receipt {
    patch: Digest, plan: Digest, decisions: Digest, target: TreeDigest,
    actual: TreeDigest, outcomes: Vec<(OpId, Outcome)>, edits: Vec<Replacement>,
    entries: Vec<EntryWrite>, audit: Audit, inverse: Inverse,
}
```

A replacement uses a zero-based half-open range on **the original T**. Entry writes represent creation, deletion, kind, mode and link changes. An absent file and an empty file have distinct states. Full-file entry operations may wrap content edits, but the underlying bytes have one accounting owner. The inverse stores ranges on U with original target bytes, entry metadata and absence markers.

### Prepare

1. Validate schema and policy versions, hashes, blob lengths, locators, scopes, unique IDs and dependency closure. Bind decisions to the exact plan digest. Recapture T and compare identities including paths, entry kinds, modes, file content and link targets. A change outside the intended edit still makes a saved whole-tree binding stale.
2. Resolve items, parents and neighbors against the final layout. Check uniqueness of every source, destination, gap, receiver and conditional context. Evacuate children before deleting their parent. Reject unresolved operations, illegal insertions, scope changes without authority, competing writes, dangling references and cyclic dependencies.
3. Detach and assemble using the original immutable buffers. For a moved-and-edited subtree, merge changes into the detached bytes, account for continuing children once, then insert the composed subtree. Never read a later source from an earlier modified buffer.
4. Lower to sorted disjoint replacements per file. Group a shared separator once. Coalesce insertions in one gap only when the declared sibling order or an explicit decision determines their order. A sort by ID cannot decide a semantic tie. Sweep from left to right copying untouched slices and new bytes. Check preimage hashes and exact bytes.
5. Preserve spacing and terminators by default. Record every permitted delimiter, indentation and separator adaptation separately. Do not reformat the file or rewrite protected string contents, macro bodies or ambiguous trivia. Refuse any adjustment the language profile cannot justify.
6. Reparse touched syntax. Check expected kinds, enclosing parents, slot order, legal separators and attachment boundaries. Reject newly introduced parse errors or loss of reliable structure in affected regions. Allow an exact opaque replacement only with its independent preimage guard. Report unresolved semantic follow-up such as module registration or import repair.

### Stage and publish

- Use a new output path outside all input trees, repository administration paths and artifact stores. Reject an existing destination, lexical or physical overlap, escaping components, platform aliases, symlink traversal and file/directory prefix collisions. Resolve parents through trusted directory handles and repeat checks when publishing.
- Create a private sibling staging directory on the output filesystem. Materialize the complete selected inventory including untouched files, empty entries, executable modes and literal symlink targets. Never traverse created links to write children. Do not silently downgrade unsupported modes or links.
- Recapture staging through the provider. Compare it to the candidate, then audit its effects against the original ledger and T. Recheck the live input and output guards. On failure leave the inputs unchanged, remove only owned temporary data and publish no result.
- Prepare a complete receipt, including inverse blobs, in a separate private artifact location. Bind it to the audited tree digest. Keep artifacts outside U so its inventory is exact. Use a no-replace rename for the staged tree on the same filesystem. If no safe no-replace operation is available, report the unsupported capability before mutation.
- The tree rename is the publication point. Do not claim that a tree and a separate receipt path can be atomically renamed together. Persist a recoverable pending record before the rename. On interruption compare the destination with the expected actual digest. If it matches and publication ownership is established, finalize the pending receipt. If absent, cancel or retry from fresh guards. On a different or unidentifiable destination stop for review. Never overwrite it. Report a post-publication receipt failure distinctly with the recovery location.

### Lowering F07

For the [placed result](../spec/scenarios.md#f07), replace T `[18,29)` with the incoming call and T `[33,66)` with C `[36,104)`. One physical splice carries both removal and insertion. Keep evidence for D and A separately. For the new-file choice, delete the second range and create the new entry using the same addition bytes. Verify unchanged paths for both choices.

## Independent verification

`verify(plan, decisions, T, U)` accepts an arbitrary observed result. It can run after a manual resolution. It must work without a receipt and without using the edit executor to generate its expected answer.

1. Validate the original patch, decisions and target. Derive effect predicates from the original source, validated target mapping and explicit choices. An effect states exact replaced content, absence, multiplicity, constrained location, parent, attachment, allowed adaptations and entry metadata. Track any reviewed replacement separately from the original bytes.
2. Capture U independently and compute T → U, including untouched paths, raw ranges and metadata. Find candidate witnesses using stable locations and anchors, then check exact content. Count possible duplicates across the selected scope. Use a single-use allocation of observed changes to original effects. A shared physical splice can be subdivided by source and destination ranges.
3. Verify every satisfied effect against T and U. A claimed prior addition must occur with the right count at the intended location. A claimed deletion must have positive absence evidence. A name-only match, a missing parser node or an unsearchable candidate cannot prove it.
4. Check unaffected bytes by subtracting authorized old and new ranges and comparing the remaining mapped runs and inventory. Report unexpected creations, mode changes, link changes, orphan gaps, unplanned deletions and additional copies. A clean operation summary cannot excuse one unrelated edit.
5. Produce evidence per original ID, including original, target and result ranges, candidate alternatives and unmatched effects. Compare actual postconditions to the approved resolution and separately report divergence from the original request. An alternative implementation with unknown equivalence stays reviewable.

Report the [public verification findings](../spec/editing.md#apply-and-verify) for each effect.

Check uniqueness **before** set comparisons. For a completed application require the disjoint union

```text
original IDs = applied IDs ⊎ satisfied IDs ⊎ explicitly dropped IDs
```

A dropped operation carries its reason and cannot count as preservation. A reviewed replacement may satisfy its explicitly authorized predicate while remaining different from the original. Show both facts. Require exact effect coverage under each outcome, including adaptations, and no unexplained observed effects. A blocked write or failed verification exits 2. Corrupt input or a failed adapter exits 1.

For inversion verify the exact result digest, postimages and receipt binding before running the inverse through staging. Compare the restored tree to the original target digest and inventory. Reject any intervening edit. Inversion restores T, which can differ from the original parent of the incoming change.

## Selective actions

### Move one item

Resolve a unique path, syntax kind and name with an optional parent, range and fingerprint. Find a legal destination with an explicit anchor or a unique legal gap. Move the current full declaration, attached docs and attributes. Repair the old gap and the new separator with separate, guarded edits. Keep detached comments at their original location unless a choice assigns them. Retain an emptied source file unless its removal was requested.

A method move checks receiver, enclosing impl or trait, generic context, bounds, name collisions and conditional attributes. Two compatible impl blocks require a more specific destination. Incompatible receiver semantics, an ambiguous attached comment or a missing anchor blocks execution. Validate the resulting syntax and report references requiring follow-up.

### Undo location

Follow the original patch's moved item to the current target. Map the former parent and surviving neighbors forward. Move the **current** declaration back to the unique original gap. Preserve its current name, body, docs and subsequent edits. A deleted parent, multiple continuations, ambiguous order or a now-occupied destination requires a decision. This operation can succeed after edits that would make exact transaction inversion stale.

### Restore selected losses

Index deleted fragments independently of line-diff grouping. Store old source range and digest, enclosing item, attachment side, neighboring substantive tokens or statements and fragment kind. Select `doc`, `comment`, `attribute`, `assertion` or an exact fragment ID. Require explicit selection of executable or conditional content. Never reconstruct executable syntax from a summary.

Map the current enclosing item first. For an interior comment require a unique compatible attachment gap using the previous and next surviving statements or boundary and the original attachment side. Search for shifted, edited or repeated copies before inserting. Preserve the original payload and show competing contexts if its anchor disappeared. Recompute restoration after success to obtain no new missing fragments. Reusing a saved transaction against the changed tree fails its original guard.

For a partial loss, align surviving comment lines within the continuing owner and check attachment before inserting the missing span. Exercise [F02](../spec/scenarios.md#f02), [F10](../spec/scenarios.md#f10) and [F17](../spec/scenarios.md#f17) independently.
