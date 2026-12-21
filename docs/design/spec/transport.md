# Carry a change across a refactor

[Product specification](../README.md#product-specification) · [Requirements](overview.md#requirement-index)

```sh
reweave diff -r feature --onto main
```

A reviewer or agent can finish analysis without choosing a destination or producing an output tree. The report and its referenced source must identify the original work, independent target changes, material at risk and every remaining decision. See the [explicit CLI workflow](cli.md#transport-and-decisions) to keep and reuse the result.

## Original change

Extract the change from the [original base B to its child C](overview.md#following-a-change). A patch captures edits, additions, removals, relocations, reorders, changes between items and file metadata. A rename and a move can be reviewed independently. Account for continuing children even when their parent is deleted. A possible rename must remain open when the evidence also supports independent deletion and addition.

Keep the patch immutable and reversible. Replaying it offline against the exact B must reproduce C byte for byte, including metadata. A complete patch contains the source it needs. A thin patch must declare omissions and require the exact base. Each operation retains its ID, source, placement, dependencies and uncertainty when applied to a different target. Neither a filter nor a change of destination changes that ID.

## Target analysis

Compare B to T independently. The target’s reorganization supplies placement evidence and contributes no incoming operations. Assign every incoming ID exactly one state.

| State | Evidence |
|---|---|
| Ready | The operation has a unique supported effect and all preconditions hold. |
| Satisfied | The effect is already present with the correct content, placement and count. |
| Needs decision | Identity, placement, content, deletion or a dependency is unresolved. Show the competing inputs and what would unblock it. |

Show original, incoming and target source for each affected item, including changes outside the original paths. Preserve ambiguity over a tempting automatic result. For an addition, show its original parent and nearest surviving neighbors mapped to T. An inferred file correspondence alone cannot determine the correct module.

The follow-moves policy allows deletion to follow an unchanged item across a relocation when its scope remains compatible. Review any independent changes to that item before allowing deletion.

## When a decision is required

| Incoming change | Evidence on T | Required outcome |
|---|---|---|
| Edit | Unique continuation with unchanged relevant bytes, including a pure move | Ready at current location |
| Edit | Same exact effect already present at the required location, with correct multiplicity | Satisfied with source evidence |
| Edit | Independent base-local edits and compatible scope | Compose and validate |
| Edit | Overlap, competing insertions, deleted target or ambiguous identity | Request a merge, identity or absence decision with B/C/T slices |
| Remove | Unique unchanged continuation, compatible scope and only position changed | Ready under follow-moves |
| Remove | Changed body, docs, attributes, children or materially different scope | Request deletion review with all surviving source |
| Remove | Independent evidence of absence under complete search | Satisfied. An unmatched edge alone cannot establish absence. |
| Add | One intact compatible parent and unique legal gap | Ready after name, duplicate and separator checks |
| Add | Missing or split parent, disagreeing neighbors or several gaps | Request placement with paths and anchors |
| Add | Equivalent item already present | Satisfied only with proven intended destination, content and count. Otherwise show collision. |
| Relocate or reorder | Target body changed, destination still valid | Move current target bytes and compose any local edits |
| Relocate | Target deleted the original item | Show the original source and absence evidence. Require a decision before recreating it or dropping the move. |
| Relocate or reorder | Both sides chose incompatible parents or orders | Request location decision |
| Residual, binary, mode, link or entry | Exact preimage and unique valid context, or provable exact result | Guarded replacement or satisfied. Otherwise request review. |
| Container deletion | Surviving target-only child or unresolved evacuation | Block deletion until every child has a safe fate |

For absence, require positive evidence such as an exact target match to the post-removal layout between unique unchanged neighbors, together with a complete search for relocated candidates. Search truncated by filtering, parse failure or a budget cannot certify absence. A deletion guard compares all material content and relevant enclosing conditions, even if the matcher ignored them.

Independent edits in the same item can compose. Identical edits count once. Different insertions at the same position conflict. Show all three versions for overlapping edits. A missing or ambiguous anchor requires review.

## Splits in either direction

- [F07](scenarios.md#f07) splits the target. A new declaration can have surviving neighbors in different files. Ask the caller to choose an existing location or a new file. Keep any competing deletion open separately.
- [F16](scenarios.md#f16) splits the incoming change. Present a separate placement question under the old file’s removal for each target-only child. Keep these children outside the incoming addition count. Allow destinations created by the split. Never silently discard a child or resurrect a target deletion.

## Decisions and verification

| Answer | Data and validation | Effect on identity |
|---|---|---|
| Confirm or forbid original correspondence | Two full locators in B and C or explicit separation. Check kind, one-to-one constraints and competing edges. | Re-extract. Issue a new patch binding and invalidate dependent plans and decisions. |
| Confirm or forbid target correspondence | B and T locators and affected choice group. Recompute target assignment and effects. | Same patch, new target plan. Rebind remaining choices. |
| Place | Existing compatible parent plus before/after anchor or explicit new path with creation mode. Validate absence, order, scope and syntax. | Original operation ID retained |
| Resolve content or deletion | Explicit scoped replacement bytes or reviewed removal, expected target fingerprint and reason. Show any overwritten target edit. | Record authorized effect alongside original intent |
| Drop | Operation ID and nonempty reason. Revalidate dependents. | Retain a distinct dropped outcome |

Answer each question at most once. Show which target changes the answer would overwrite. Recheck affected dependencies and placements after each answer. If new questions require a refreshed plan, bind answers to that plan before applying. Reject stale or contradictory instructions. A placement cannot approve an unrelated deletion.

[Apply or independently verify](editing.md#apply-and-verify) the result against every original operation. A manual result can be assessed without a receipt.
