# Move, restore and verify source

[Product specification](../README.md#product-specification) · [Requirements](overview.md#requirement-index)

```sh
reweave move parse_expr --to src/expr.rs
reweave restore -r @ --item parse_expr --only location
reweave restore -r @ --only doc,comment
```

These [commands](cli.md#move-or-restore) preview selective actions. A move addresses the live target. Restoration selects the original item in the change’s parent and follows it forward. Omitting the restore selector covers all matching losses or moves in the change. Report each blocked selection alongside the ready ones.

## Move one item

Move the current Rust function or method, including its attached documentation, attributes and internal comments. Keep detached comments where they are unless explicitly assigned. Preserve unrelated spacing and separators. Retain an emptied source file unless its removal was requested. A destination requires a unique compatible parent and either an explicit anchor or a unique legal gap.

Reject name collisions, uncertain attachment and illegal insertions. A method move checks receiver, enclosing impl or trait, generic context, bounds, name collisions and conditional attributes. Two compatible impl blocks require a more specific destination. Incompatible receiver semantics, an ambiguous attached comment or a missing required anchor blocks execution. Validate the resulting syntax and report references requiring follow-up.

## Undo location

Follow the original patch's moved item to the current target. Map the former parent and surviving neighbors forward. Move the **current** declaration back to the unique original gap. Preserve its current name, body, docs and subsequent edits. A deleted parent, multiple continuations, ambiguous order or a now-occupied destination requires a decision. This operation can succeed after edits that would make exact transaction inversion stale.

## Restore selected losses

Select `doc`, `comment`, `attribute`, `assertion` or an exact fragment ID. Keep each loss independently selectable even when several occur in a single diff hunk. Require explicit selection of executable or conditional content. Recover exact original bytes. Preserve later edits to the surrounding source.

Only restore an interior comment at a unique compatible gap on its original attachment side. Show competing contexts for missing anchors, changed ownership or ambiguous copies. Never duplicate a shifted comment. Partial recovery inserts just the missing fragment. A fresh analysis after successful restoration finds no further selected loss. A stale saved action fails.

See [F02](scenarios.md#f02) for selective recovery, [F10](scenarios.md#f10) for location recovery after a rename, and [F17](scenarios.md#f17) for a shortened comment.

## Apply and verify

Publish only a complete verified result in a fresh tree outside the inputs. Refuse changed inputs, stale decisions, unresolved questions, conflicting destinations, unsupported file types, unsafe paths or new syntax errors in affected regions. Preserve unrelated source, metadata and links exactly. A failure before publication leaves the inputs untouched and publishes nothing. If receipt completion fails after publication, report the verified result and recovery location separately.

Check any observed result U against the plan, decisions and T, including a manual result without a receipt. Report each original ID, expected and actual ranges, missing effects, extra copies and unrelated changes. Verify presence, absence, location, attachment and multiplicity. An unsearchable location cannot prove absence.

| Finding | Example | Consequence |
|---|---|---|
| `preserved` | Exactly one matching documented addition in the chosen gap | Eligible for applied or satisfied |
| `missing` | No addition or an omitted required fragment | Fail the corresponding effect |
| `diverged` | Edited body or wrong parent where the original effect was required | Review or explicit authorized replacement |
| `duplicated` | Two added functions for one requested addition | Fail and report both ranges |
| `uncertain` | Ambiguous statements or inadequate evidence of absence | Require review |

Every original operation must be applied, independently satisfied or explicitly dropped with a reason, exactly once. Require evidence for each underlying effect. A drop never counts as preservation. Report any authorized divergence from the original alongside compliance with the decision.

## Exact inversion

A receipt records the applied changes and supports exact recovery of T, including metadata and absent entries. Inversion requires the exact published result. Refuse a changed result without writing. Use [location recovery](#undo-location) to retain later edits.
