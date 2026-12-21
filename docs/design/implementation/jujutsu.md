# JJ adapter and checked history updates

**Proposed implementation** · [Requirements R13–R14, R16–R17](../spec/overview.md#requirement-index) · [Design decisions](../plan/decisions.md)

**Open investigation.** Validate the subprocess adapter first. The [JJ specification](../spec/jujutsu.md) defines the required evidence and fallback when discovery or safe writes are unavailable.

## Repository boundary

The CLI adapter owns repository access. The analysis engine sees immutable trees, typed conflict facts, identity evidence and an explicit scope. A plain two-revision `reweave diff` uses the same read provider. A stored conflict must never be silently interpreted as ordinary source containing marker text.

```rust
struct Revision {
    commit: CommitId, change: ChangeId, parents: Vec<CommitId>, tree: TreeId,
    author: Signature, description: String, predecessors: Vec<CommitId>,
}
enum Value { Absent, File(BlobRef, Mode), Link(BlobRef), Tree(TreeId), Other(TypedValue) }
struct Term { sign: Sign, ordinal: u32, value: Value }
enum PathState { Resolved(Value), Conflict(Vec<Term>) }
struct Capture {
    repository: RepoId, operation: OperationId, workspace: Option<WorkspaceState>,
    revision: Revision, paths: BTreeMap<RepoPath, PathState>, capabilities: Capabilities,
}
trait HistoryReader {
    fn pin(&self) -> Result<ReadContext>;
    fn resolve(&self, context: &ReadContext, selector: &Selector) -> Result<Revision>;
    fn capture(&self, context: &ReadContext, revision: &Revision) -> Result<Capture>;
    fn originals(&self, context: &ReadContext, current: &Revision) -> Result<Vec<Lineage>>;
}
trait HistoryWriter {
    fn commit_checked(&self, guard: &HistoryGuard,
                      edits: &ResolutionEdits) -> Result<CommittedRevision>;
}
```

Fields that cannot be recovered must be marked unavailable. Never invent an empty predecessor list or a value for an unknown term. Keep a capability record for immutable reads, typed conflict terms, historical resolution, workspace checks and conditional history updates. Ordinary reads cannot imply write capability.

## Adapter investigation

Start with a pinned JJ subprocess version. Test a Git-backed colocated repository, a nested working directory and repository selection from outside. Record the exact CLI version, repository format, operation ID and observed capability results.

1. Pin one operation. Use `--ignore-working-copy` for every inspection subprocess, including discovery, parent lookup, listing and content reads. Pin each read to that operation or reject a changed context. Resolve a selector exactly once. Reject empty or multi-result selectors for a role requiring one revision. Record full commit and change IDs separately.
2. Enumerate complete trees, including clean destinations outside conflict paths. Use unambiguous machine framing for paths containing whitespace or newlines. Retain executable flags, symlinks, empty entries, absent terms, binary data and the order and sign of each conflict term. Distinguish materialized marker text from typed source.
3. Deduplicate object reads across revisions. When the Git store mapping and object identities are proven, use batch blob reads. Resolve relative store locations against their owning repository. Otherwise use bounded parallel JJ reads and validate every result. Do not bypass typed conflict handling through a normal blob path.
4. Compare the captured values to independently built histories containing file deletion, same-path conflict, a clean split destination, mode and link changes, repeated content, partial resolution and a multi-sided conflict. Check the workspace bytes, operation head and references before and after analysis.
5. If the CLI lacks term fidelity, provenance or conditional updates, isolate a version-pinned `jj-lib` implementation of only the missing capabilities. If neither path can establish a guard, expose reduced read scope or export only. Do not enable native writes until transaction and concurrency tests pass.

## Recovery and reconciliation

Prefer explicit B, C and T. Verify B is the selected parent of C and T is the intended target of R. For existing conflicts examine historical operations and predecessors, respecting rewrite direction, parentage, change lineage and recorded operation context. If there are several plausible originals, present candidate IDs and relationships and request explicit selection. A change ID alone cannot identify a particular revision.

For a recoverable case build a patch from B → C, prove exact reconstruction, then plan it against T using the independent B → T mapping. Treat R as reconciliation evidence.

Build proposed effects on T, then calculate the minimum guarded changes against R. Retain a ledger of each item's B, C, T and R evidence and the disposition of every effect. Never replace all of R with a reconstructed target tree.

## Transaction and replay

**Native application.** Require an explicit `reweave jj apply` command and a supported checked transaction. Bind repository, operation head, workspace identity and state, R commit and tree, touched path/term fingerprints, policy, decisions and allowed graph changes. Refuse unsnapshotted or uncheckable workspace changes that could be overwritten. Lock and recheck those preconditions inside the transaction. Construct and validate the exact proposed tree and graph before committing. Reject descendant rewrites, reference movement or workspace effects outside the approved scope.

Preserve change identity, description, author metadata, expected parents, unaffected revisions, bookmarks and unrelated conflicts. Verify the actual resulting revision and graph after committing. On a pre-commit failure abort without publication. On post-commit mismatch stop further replay, record old/new operation and commit IDs, report the discrepancy and require guarded recovery. Never issue an unqualified rollback against a repository that may have advanced.

Record the complete original chain before rewriting. For each index `i` extract the original parent → child change. For the first change use the selected new base. For each subsequent change use the **verified rewritten parent**. Record old parent, old child, new parent, new child, change ID, tree digest, metadata, operation, patch, plan, decisions and receipt digests in an ordered checkpoint.

Exercise these boundaries with [real rebases and concurrent operations](testing.md#write-and-history-tests). Native transaction support remains conditional on these checks.
