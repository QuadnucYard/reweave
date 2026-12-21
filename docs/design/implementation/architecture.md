# Workspace and data flow

**Proposed implementation** · [Requirements R01–R17](../spec/overview.md#requirement-index) · [Design decisions](../plan/decisions.md)

Compare the original parent B to the incoming child C to recover the change. Independently compare B with the reorganized target T to find new locations. Plan the incoming operations on T and check the actual output U. An open decision is a normal analysis result.

## Workspace and ownership

Build a Rust workspace. Port the existing two-tree comparison engine, providers and review UI into independently buildable Reweave packages. Rebuild the change history by behavior. The only executable is `reweave`. Keep all first-party profiles, test data and expected results in this repository. No sibling checkout, shared history or installed predecessor binary is required.

Each package lives under `crates/<package>/`. Module names below are relative to `src/`. Add a package only when its first working slice needs it.

| Package | Modules and responsibility | Workspace dependencies |
|---|---|---|
| `reweave-model` | `source`, `forest`, `correspondence`, `diff`, `patch`, `plan`, `receipt`, `wire`. Validated value objects, immutable buffers and structural invariants. | None |
| `reweave-parse` | `profile`, `extract`, `extent`, `tokens`, `layout`, `insertion`. Interpret pinned grammars and language rules. | model |
| `reweave-engine` | `features`, `matching`, `structural`, `local`, `extract`, `transport`, `edit`, `restore`, `verify`. Pure transformations and validation. | model, parse |
| `reweave-report` | `project`, `comments`, `statistics`, `terminal`, `intraline`, `files`, `agent`, `json`. Convert finished results and referenced blobs into views. | model |
| `reweave-cli` | `args`, `commands`, `providers/{directory,git,jj}`, `bundle`, `publish`, `output`. Own file access, subprocesses, environment, version checks and transactions. | model, engine, report |
| `reweave-tests` | Unpublished. Scenario discovery, independent byte and report checks, generators, process drivers and disposable histories. | Public library interfaces and the built executable |

Use Tree-sitter with pinned first-party grammar crates, `blake3` for persisted digests, `imara-diff` for line and token alignment, `serde` with JSON and TOML, `clap` for the CLI and `anstyle` for terminal styling. Lock dependencies, record grammar compatibility, and keep parser nodes and VCS library types private to their boundaries. Pin a native JJ adapter separately if the tested CLI cannot supply the needed operations.

```mermaid
flowchart TD
    B["B · original parent"] --> BC["Compare B with C"]
    C["C · incoming child"] --> BC
    B --> BT["Compare B with T"]
    T["T · reorganized target"] --> BT
    BC --> P["Extract patch and prove replay"]
    P --> L["Plan on T"]
    BT --> L
    L --> V["Render evidence and decisions"]
    L --> D["Validate choices and compute final layout"]
    V --> Q["Caller choices"]
    Q --> D
    D --> E["Prepare candidate U"]
    E --> A["Audit effects and untouched source"]
    T --> A
    P --> A
    A --> O["Publish verified output and receipt"]
    U["Manually prepared U"] --> A
```

## Library boundary

The signatures below specify responsibilities and ownership. `Result<X>` abbreviates `Result<X, Error>`. Large return values own shared immutable buffers. `Engine` holds validated profiles, a versioned policy and an extraction cache scoped to the run.

```rust
trait Provider {
    fn capture(&self, scope: &Scope) -> Result<Snapshot>;
}

impl Engine {
    fn inspect(&self, tree: &Snapshot) -> Result<Forest>;
    fn compare(&self, old: &Snapshot, new: &Snapshot,
               options: &CompareOptions) -> Result<VerifiedDiff>;
    fn extract(&self, diff: &VerifiedDiff) -> Result<Patch>;
    fn replay(&self, patch: &Patch, base: &Snapshot) -> Result<Snapshot>;
    fn transport(&self, patch: &Patch, target: &Snapshot,
                 constraints: &Constraints) -> Result<Plan>;
    fn resolve(&self, plan: &Plan, choices: &Decisions) -> Result<Resolution>;
    fn prepare(&self, plan: &ResolvedPlan, target: &Snapshot) -> Result<Candidate>;
    fn verify(&self, plan: &Plan, choices: &Decisions,
              target: &Snapshot, actual: &Snapshot) -> Result<Audit>;
    fn plan_move(&self, target: &Snapshot, request: &MoveRequest) -> Result<Plan>;
    fn plan_restore(&self, patch: &Patch, target: &Snapshot,
                    request: &RestoreRequest) -> Result<Plan>;
    fn invert(&self, receipt: &Receipt, actual: &Snapshot) -> Result<Candidate>;
}

enum Resolution { Open(Plan), Complete(ResolvedPlan) }

fn project(input: ReportInput<'_>, view: &View) -> Result<Report>;
fn render(report: &Report, blobs: &BlobSet, format: Format, out: impl Write) -> Result<()>;
```

- The CLI composes the explicit operations in memory for `diff --onto`, revision-based `restore` and `jj analyze -r`. Resolve selectors once and use the same verified patch, plan and evidence as a saved workflow. Persist artifacts only on request. Both `resolve` and `place` validate typed answers against the plan before preview or serialization.
- Ordinary `diff` captures both endpoints once, invokes `compare`, then projects and renders. `inspect` forces extraction even for unchanged files. The CLI obtains profile metadata from the engine. Diagnostic review uses a separate `compare_unverified` entry point returning an ordinary `Diff` and check status. Only the verifier can construct `VerifiedDiff`. An unchecked review value cannot be passed to `extract`.
- `extract` requests complete evidence, verifies the pair, constructs a patch and checks independent replay before the CLI saves it. `transport` loads that bundle, reconstructs the original base, captures T and reuses the base forest where possible. The planner receives the target diff and original operations separately.
- `explain` loads a plan with its sources and reads no mutable workspace. `show` resolves a selected payload directly. Filters cannot alter the underlying evidence.
- `apply` reloads T, checks bindings, resolves decisions, prepares U, stages and recaptures it, and calls `verify`. Only a successful audit can construct the private publication capability. `verify` can also inspect a manually prepared U without a receipt or staging step.
- `move` and `restore` build new operation ledgers with explicit intent and source provenance. They use the same planning, decision, verification and publication code.

An open question is a valid plan value. An incomplete identity search is a limitation on the affected operations. A structural fallback is a diagnostic on a complete byte comparison. Distinguish `Input`, `UnsupportedFormat`, `CorruptArtifact`, `Adapter`, `Invariant`, `Stale`, `Blocked`, `Verification` and `Publication` failures. Include stage, stable code, affected side/path/range or operation, evidence, and a concrete recovery action. Never issue a verified value after an invariant failure.

## Provider and report boundaries

Use a NUL-delimited recursive Git tree inventory with batch object reads by resolved ID. Check type, declared length and exact content. Share immutable blobs across both sides. For [JJ reads](jujutsu.md), pin one operation and retain typed conflict terms.

The report projection receives verified facts and referenced bytes. It never invokes matching. See [comparison](comparison.md), [transport](transport.md), [artifacts](artifacts.md) and [execution](editing.md) for the proposed representations behind the library boundary.
