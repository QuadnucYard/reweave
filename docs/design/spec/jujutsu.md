# Resolve Jujutsu conflicts

[Product specification](../README.md#product-specification) · [Requirements](overview.md#requirement-index)

A Jujutsu (JJ) conflict can expose only part of an incoming change. Reweave recovers the original parent and child when possible, maps the change across the target, and preserves clean and manual work already present in the stored result. It must be possible to inspect a conflict without changing any workspace, bookmark or revision.

```sh
reweave jj analyze -r @
```

## Inputs and capabilities

| Symbol | Meaning | Use |
|---|---|---|
| B | Original parent | Base for both comparisons |
| C | Original child of B | B → C supplies all incoming operations |
| T | Target parent after reorganization | B → T locates existing declarations |
| R | Current stored revision under inspection | Retains clean work, unresolved terms and manual resolutions |
| U | Candidate result reconciled with R | Subject of verification and possible publication |

For routine inspection use `reweave jj analyze -r @` or substitute another stored revision for R. Add `--out "$PLAN"` to save a recovered plan. Infer T only from a unique supported parent of R. Recover B and C using the lineage checks below. Report all four commit IDs when successful. An ambiguous or missing role yields a labeled inventory with candidate relationships and the explicit invocation below. Do not emit an executable plan from incomplete provenance.

For explicit inputs use the following workflow. Save B and C commit IDs before an intentional rebase. The shell variables below designate immutable commit IDs. `PLAN` and `EXPORT` are fresh locations outside every tracked tree.

```sh
reweave jj analyze --base "$B" --incoming "$C" --onto "$T" --current "$R" --out "$PLAN"
reweave explain "$PLAN" --format agent
reweave jj export "$PLAN" --decisions "$CHOICES" --out "$EXPORT"
```

Stored `@` can be older than the live directory. Report that distinction. A user can explicitly capture live source as a separate directory input. Never change a default workspace, trigger a snapshot, run checkout or create a new revision merely to inspect another revision.

## Recover the incoming change

Prefer explicit B, C and T. Verify B is the selected parent of C and T is the intended target of R. For existing conflicts examine historical operations and predecessors, respecting rewrite direction, parentage, change lineage and recorded operation context. If there are several plausible originals, present candidate IDs and relationships and request explicit selection. A change ID alone cannot identify a particular revision.

When historical discovery cannot recover B or C, return a clearly labeled conflict inventory containing available terms, absent entries, unresolved paths, the scope limit and a command for supplying revisions. Failure to read an explicitly requested revision is an input error. Keep multi-sided terms visible. Unknown side mapping, unsupported conflicted inputs or unresolved lineage block automatic application.

For a recoverable change, show the [original operations and target evidence](transport.md) even for clean destinations outside the conflict paths. Preserve all signed terms in order, including absent entries. Distinguish a stored conflict from source containing literal conflict markers. See [J01](scenarios.md#j01) and [J07](scenarios.md#j07) for opposite directions of a split.

## Reconcile with the stored revision

Show how each proposed effect relates to R. Preserve work already present in R when carrying the original change onto T.

| State in R | Required action |
|---|---|
| Unrelated clean path or conflict | Copy its exact entry or signed terms unchanged. |
| Intended effect already present | Verify identity, bytes, location and multiplicity. Count it once as satisfied. |
| Independent clean or manual edit | Preserve it. Compose only with proven disjoint edits in shared coordinates. |
| Overlapping manual resolution or unknown provenance | Show current, incoming and target evidence. Request an explicit resolution. |
| Supported two-sided conflict | Identify all original terms, account for clean destinations and project the checked replacement or deletion. |
| Unsupported ancestry, multi-sided shape or unrepresentable term | Keep its inventory and block the affected write. |

## Export and native application

**Export first.** Support a single two-sided conflict with all affected destinations. Write replacement blobs, deletion instructions, modes, expected prior entries, term fingerprints, plan digest and verification evidence outside the workspace. A deletion is explicit. An omitted path is unchanged. Verify the overlaid result and all unrelated terms, including other outstanding conflicts. Exporting has no history effect.

**Native application.** Only an explicit `reweave jj apply` on a supported backend may update history. Refuse stale plans, concurrent changes and any update that could overwrite unsnapshotted or uncheckable work. Do not rewrite descendants, move references or change workspace state beyond the authorized scope.

Preserve change identity, description, author metadata, expected parents, unaffected revisions, bookmarks and unrelated conflicts. Verify the actual resulting revision and graph after committing. On a pre-commit failure abort without publication. On post-commit mismatch stop further replay, record old/new operation and commit IDs, report the discrepancy and require guarded recovery. Never issue an unqualified rollback against a repository that may have advanced.

## Linear stack replay

Replay each original parent-to-child change on the verified result of its predecessor, starting with the chosen new base. Verify every intermediate tree, parent and change identity. Keep an ordered mapping of original and rewritten revisions for recovery.

Stop at the first unresolved identity, placement, validation failure or concurrent operation. Keep the verified prefix. Resume only after rechecking repository identity, operation history, prefix mapping, parent edges, tree digests, policies and remaining originals. Reject merges, divergent predecessors, missing parents and unsupported graph effects before mutating the affected history. Later changes cannot repair a misplaced earlier edit for acceptance purposes.
