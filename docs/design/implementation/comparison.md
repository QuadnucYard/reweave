# Source model and comparison engine

**Proposed implementation** · [Requirements R01–R06, R15–R16](../spec/overview.md#requirement-index) · [Design decisions](../plan/decisions.md)

The [review specification](../spec/review.md) defines the visible facts. Use one comparison and accounting engine with declarative language profiles. The retrieval channels, solver and calibration below are proposals. Validate them against the [regression inventory](testing.md#regression-inventory) before fixing a policy.

## Source model

### Capture and scope

```rust
struct Snapshot {
    id: TreeDigest, scope: Scope, entries: BTreeMap<RepoPath, Entry>, blobs: BlobSet,
}
enum Entry {
    File { mode: Mode, data: BlobRef },
    Symlink { target: BlobRef },
}
struct BlobRef { digest: BlobDigest, len: u64 }
struct Span { file: FileId, start: u64, end: u64 }
struct SourceRef { tree: TreeDigest, path: RepoPath, start: u64, end: u64,
                   kind: SourceKind, digest: BlobDigest }
```

A missing entry is absent from the map. A zero-length file has a real entry and digest. Directories are implicit path prefixes. The portable mode contract distinguishes regular and executable files. Preserve any additional supported mode bits explicitly in the scope and representation. Reject unsupported fidelity before publication. A symlink's data is its literal target. Binary, malformed and oversized content is a property of a file's analysis, independent of its entry kind.

1. **Directory capture.** Enumerate deterministically, including working-copy modifications and untracked files. Exclude VCS administration directories (`.git`, `.jj`, `.hg`, `.svn`). Exclude build, ignored or generated paths only by a recorded scope rule. Offer a named review exclusion set for `target`, `node_modules`, `.venv` and `__pycache__`. Record the rules and observed exclusions. A single file is a one-entry tree under its basename.
2. **Revision capture.** Use the complete tracked tree at a resolved immutable ID. Preserve raw path separators, modes, blobs and link targets. Read each unique object once across endpoints. Reject missing objects, unsupported entries such as unresolved gitlinks, and incomplete reads. Keep JJ conflicts in a separate inventory of signed, ordered terms with explicit absent entries until a resolution is verified.
3. **Path and I/O safety.** Intern exact relative component sequences. Use `/` as the wire separator and losslessly encode non-UTF-8 components. Reject absolute paths, NUL, empty components, traversal, drive or UNC escapes, prefix collisions and alternate separator aliases at the destination. Check case, Unicode, reserved-name and symlink collisions on the actual output platform. Never follow links while enumerating, reading payloads or traversing output parents. Refuse special files that cannot be captured faithfully.
4. **Immutability.** Read once into shared buffers or immutable spooled blobs. Check file identity, size and metadata across reads and check the final inventory. Retry a changed capture as a whole or fail with `input-changed`. Never substitute an empty buffer when bytes are unavailable. Parser size limits select opaque handling. Missing content is an input failure.
5. **Identity.** Compute the tree digest over the scope policy and ordered path/kind/mode/length/blob records. Keep observed exclusions and endpoint provenance alongside it. Paths are case-sensitive in memory. Absolute roots, timestamps and workspace labels cannot affect identity. Publication rechecks the live target against the bound snapshot. Coverage always states its scope.

### Forest and language profiles

Use dense, snapshot-local file and entity IDs. Cache a lossless path basename and extension for language detection. A file root covers `[0,len)`, even when empty. Coordinates use bytes. Line and column tables serve display only. Serialized references use the tree, relative path, range, source kind and digest of the exact slice. Names are selectors and may resolve to several declarations.

```rust
struct Entity {
    syntax: SyntaxKind, category: Category, role: MatchRole,
    name: Option<Symbol>, name_span: Option<Span>, owner_hint: Option<OwnerHint>,
    parent: Option<EntityId>, core: Span, full: Span,
    header: Option<Span>, body: Option<Span>, layout: Vec<Part>,
}
enum Part { Fragment(Span), Child(EntityId) }
enum MatchRole { Global, ParentLocal }
struct Forest {
    tree: TreeDigest, profile: ProfileDigest, roots: Vec<EntityId>,
    entities: Vec<Entity>, tokens: Vec<Token>, diagnostics: Vec<Diagnostic>,
}
```

Keep three facts separate. Physical location describes the file and range. Lexical parent describes containment. An owner hint describes, for example, the target type of an `impl`. Two implementation blocks can have the same owner. A syntax hint cannot establish type identity.

A profile under `languages/<language>/` contains `language.toml`, `entities.scm`, token and attachment rules, insertion capabilities and profile cases. Bundled profiles currently cover `rust` (`.rs`), `javascript` (`.js`, `.mjs`, `.cjs`, `.jsx`), `typescript` (`.ts`, `.mts`, `.cts`), `tsx` (`.tsx`), `python` (`.py`, `.pyi`) and `typst` (`.typ`). Version the schema, dialects, grammar, extensions, query bytes, priorities, compatible kinds, parent rules, wrappers, protected regions, indentation and separators. Reject incompatible grammars, unknown required captures, ambiguous associations and invalid priorities at load time. Load only trusted bundled grammars. The profile supplies data and typed policies. The assignment engine has no language-specific branches.

For example, the interpreter handles each query match as a unit so that a name, owner and body stay associated with the right entity.

```scheme
(function_item name: (identifier) @name body: (block) @body) @entity.callable
(impl_item type: (_) @owner body: (declaration_list) @body) @entity.container
(enum_variant name: (identifier) @name) @entity.member
```

| Rust construct | Extraction and matching policy |
|---|---|
| Free function, method | Global callable, including methods under split or unmatched impls. Keep receiver, trait path, generics and bounds as context. |
| Struct, enum, union, trait, type alias | Named type with header and nested members. Keep named variant fields inside their variant. |
| Module, impl | Container with separately owned header, delimiters and gaps. Record declarations without bodies. |
| Field, variant | Parent-local initially. Refine through matched parents. Allow distinctive fields to move between owners when independently supported. Visibility changes stay visible. |
| Constant, static, associated type | File bindings can match globally. Associated constants and types inside impls or traits follow their matched parent. |
| `use` | Group contiguous imports with the same first source segment, including their actual line endings. Whitespace may intervene. Comments, another source or code break the group. Preserve distinct groups even if reported in one section. |
| Macro, conditional syntax | Capture named macro definitions, keep interiors opaque to structural writes, and retain conditional attributes as evidence and exact text. |

### Ownership algorithm

1. Parse original bytes. Collect per-match core, name, header, owner and body spans. Classify identifiers, literals, comments, syntax, protected text and significant tokens with offsets. Capture full comments, including those in function bodies. Missing zero-width nodes supply diagnostics only.
2. Include leading spaces or tabs when they are the only prefix on the line. Expand outward over adjacent outer docs and attributes, wrapper nodes and profile-approved trailing delimiters or same-line comments. Leave inner docs and inner attributes with the container. Keep ambiguous standalone comments in gaps with candidate attachment hints. A shared prefix belongs to its group.
3. Merge duplicate captures by declared priority. Sort by start ascending, end descending and stable syntax keys. Accept only disjoint or strictly nested extents under a synthetic root. Shrink optional expansions on crossing ranges. If a reliable boundary cannot be recovered, make that region opaque and diagnose it. Never swallow a known continuing child with a fallback.
4. Build containment with a stack. For each container emit all intervening nonempty fragments and ordered child slots. Core, header, body, token and annotation spans are indexes into these bytes. Only direct fragments own bytes.
5. Recursively expand child slots and concatenate original fragments. Require exact equality to each captured file. Sweep sorted owned intervals from zero to file length to reject holes, overlaps, invalid endpoints or repeated children. Validate reachability, same-file containment, parent links and order.

For example, this two-line file has one LF after each line.

```rust
/// Parse a lambda expression.
fn parse_lambda() { read_lambda(); }
```

The callable's core is `[31,67)` and its full span is `[0,67)`. The root owns the LF at `[67,68)`. The addition's complete transferable payload references both pieces once. An attached doc can be selected separately without taking a second copy of its bytes.

For parser errors, preserve reliable islands only where bounds are sound. Otherwise retain an exact root fragment with a diagnostic. Compare unsupported encodings, BOMs, CRLF, missing final newlines and binary data without conversion. An opaque file permits an exact guarded replacement when the necessary preimage is known. It supplies no structural insertion capability.

Python exercises wrapper ownership through decorated functions and classes. Include the decorators, retain leading indentation and protect strings and indentation-sensitive suites. Validate the new profile through the same APIs and reconstruction checks. Leave transformations pending when safe indentation cannot be established.

## Comparison

The reusable entry point orchestrates the comparison without performing I/O. The following call sequence defines the internal boundaries. The checks run even when the caller asks to see only a single path.

```text
compare(old, new, options)
  left, right = inspect_both(old, new, options.evidence_scope)
  verify_forest(left), verify_forest(right)
  index = features.build_pair(left, right)
  graph = matching.retrieve(index, options.constraints)
  primary = matching.assign_and_refine(graph, options.policy)
  slots = structural.align(left, right, primary)
  units, modified = local.compare_owned(left, right, primary, slots)
  facts = structural.classify(primary, slots, modified)
  diff = assemble(left, right, primary, slots, facts, units, inventory_delta(old, new))
  return verify.diff(diff)
```

Order alignment determines where comparisons may stop and start. Compute direct modification flags only after those comparisons. The input scope can change the result. A view filter has no access to this pipeline.

### Correspondence

Build a partial one-to-one mapping between old and new entities. A primary edge means continuation. A copy, split or consolidation is additional evidence and owns no source. File-root pairings only help align residuals. An item can move to any compatible file regardless of the root pairing.

```rust
struct Correspondence {
    accepted: Vec<Edge>, alternatives: Vec<ChoiceGroup>,
    unmatched_old: Vec<EntityId>, unmatched_new: Vec<EntityId>,
    roots: Vec<RootPair>, constraints: Constraints, limits: Vec<LimitHit>,
}
struct Edge { old: EntityId, new: EntityId, state: MatchState, evidence: Evidence }
enum MatchState { ConfirmedByUser, Strong, Tentative, Ambiguous, Unmatched }
struct Evidence {
    channels: Vec<Contribution>, available: FeatureMask, score: Score,
    margin: Option<Margin>, conflicts: Vec<Reason>, search: SearchStatus,
}
```

Each choice group carries endpoints, possible edges, the possibility of no match, reasons and affected IDs. Keep scores as versioned, deterministically rounded integers in persisted data. A margin measures alternatives under a policy. It is not a probability.

1. **Extract features.** Hash full and core bytes separately. Derive significant tokens, a declared-name-erased header, name and owner keys, body token shingles, structural subtree fingerprints, and both ordered and multiset child summaries. Preserve identifiers, literals and conditional context in at least one channel. A structural fingerprint combines grammar-qualified kind, field roles, selected terminals and ordered children. Store bottom-up summaries to avoid copying entire subtrees at every level.
2. **Retrieve in both directions.** Union exact, significant-token, name/kind, owner, normalized header, rare body and child postings. Deduplicate edges before solving. Require compatible language, dialect, category, syntax and role. Refine local members under corresponding parents. Keep the profile's explicit field-relocation exception narrow. Reserve exact and distinctive alternatives when postings are crowded. Mark affected groups on any truncation.
3. **Seed reliable matches.** Same-path byte-identical files support stable recursive pairing. Keep these files searchable for twins, destination collisions and possible copies. Revisit an anchor on contradictory evidence. A name, file, line or shared boilerplate shape alone cannot establish identity. Validate exact claims against original bytes. Enforce explicit required and forbidden pair constraints first, checking both endpoints, snapshot bindings, legality, uniqueness and consistency.
4. **Score intrinsic evidence.** Start with token triples and one ordered hash for shorter nonempty streams. For shingle multiplicities `a_s,b_s` and capped rarity weights `w_s`, use `I = Σ w_s min(a_s,b_s)` and total weights `A,B`. Measure symmetric similarity `2I/(A+B)` and containment `I/A` and `I/B`. With empty inputs mark missing evidence. Require enough informative overlap or independent corroboration. A common signature can support a substantially edited function with a distinctive name and an established owner. A tiny common body alone cannot.
5. **Assign.** Remove illegal and insufficiently supported edges. Partition the sparse bipartite graph into connected components. Maximize `Σ(score − acceptance penalty)` over selected pairs with each vertex used at most once. Sparse min-cost flow can encode unit capacities, negative utility costs and zero-cost unmatched arcs. Leave nonpositive matches out. Stable path/range ordering resolves computational ties. Keep equal explanations ambiguous.
6. **Refine once.** Aggregate reliable matched children in both directions to estimate parent and owner correspondence. Use fractions on both sides and evidence from headers. Rescore weak candidates and expand owner neighborhoods. Re-solve affected components, including any joined by new edges. Retain intrinsic floors. Never let tentative pairs confirm one another. Abstain on unstable assignments.
7. **Measure stability.** In small contested components forbid the selected edge and solve again. Record the objective difference and competing assignments. For larger graphs report local margins at both endpoints as estimates. Broad repeated buckets, near ties, exhausted budgets and approximate solutions keep affected identities uncertain, including exact twins.
8. **Choose the policy.** Ordinary review may show a tentative continuation with evidence. Strict comparison accepts only strong or legally confirmed pairs. Extraction and transport use strict evidence and retain unresolved candidates as linked groups. A tentative delete/add representation cannot bypass a write guard. In particular, an unmatched candidate after a truncated search supplies no proof of absence.

### Experimental weights

For initial comparison experiments use these relative weights. Reproduce them in the policy record and calibrate on development cases before freezing evaluation. Missing channels reduce evidence coverage. Renormalizing a single weak channel to a perfect score is unsafe.

| Category | Body | Header | Name | Child or owner context |
|---|---:|---:|---:|---:|
| Callable | 50 | 20 | 15 | 15 |
| Type | 15 | 10 | 20 | 55 |
| Container | 10 | 15 | 10 | 65 |
| Member | 30 | 10 | 25 | 35 |
| Import | 50 | 30 | 20 | 0 |
| Other | 50 | 20 | 20 | 10 |

### Structural facts and aggregation

For every accepted pair record old and new names, paths, parents, owner hints and ordinals. Compute changed name, physical relocation, reparenting, changed owner hint, sibling reorder and exact direct modification independently. Derive subtree changes separately. A line-number shift alone changes none of these facts.

- A child staying with a moved parent inherits the movement. An independent reparenting or reorder remains visible. A moved parent counts once even if every child changed paths. For an unambiguous complete file rename, record a root movement and inherited child locations. When just one function changes files while both original paths remain, record the explicit function move. A partial split never makes a bookkeeping root pairing an assertion that every child followed it.
- For corresponding parents, exclude insertions, removals and children leaving the parent. Read old ordinals in new order. A deterministic longest increasing subsequence (LIS) supplies stable anchors. For `A B C D E` becoming `B C A E D`, ordinals `2 3 1 5 4` have an LIS of length three. Two repositionings suffice. Retain both actual sequences, since several minimal explanations can exist.
- For each original container and path, group accepted independently continuing roots by destination, including the retained portion. Count a moved subtree once. Show counts, fractions, header compatibility and uncertainty. One origin with supported parts in several destinations is a split. Reverse the grouping for consolidation. A single weak edge cannot prove either. Keep a supported original when a copy appears, with a separate addition and a possible-copy annotation.
- Pair same-path roots for residual alignment first, then use unique supported overlap for remaining roots. If a wrapper disappears while its children continue, compare its direct fragments alone. Display child references at former slots. Multiple destinations cannot consume the original wrapper repeatedly.

### Canonical local diff

```rust
struct Comparison {
    owner: ComparisonOwner, old: Vec<Span>, new: Vec<Span>, script: Vec<Edit>,
}
enum Edit {
    Equal { old: Span, new: Span },
    Delete { old: Span }, Insert { new: Span },
    Indentation { old: Span, new: Span },
}
struct Diff {
    old: Forest, new: Forest, pairs: Correspondence, facts: Vec<Delta>,
    placements: Vec<PlacementDelta>, entries: Vec<EntryDelta>,
    units: Vec<Comparison>, diagnostics: Vec<Diagnostic>,
}
```

Side is fixed by the field. A comparison owner is a pair, one-sided entity or file root. For a leaf, compare attachments, header and body as contiguous regions where reliable. Clip any proposed split at child boundaries. For a container replace continuing child slots by match IDs and partition the direct fragments at the LIS anchors. Pair gaps within each interval by exact equality, then ordered alignment with a skip cost. Unpaired regions become explicit deletions or insertions. With uncertain alignment use smaller one-sided units. A hunk cannot join bytes across an intervening child.

Align lines with terminators retained. Match reindented lines by a temporary key, then inspect original bytes. Classify an indentation edit only for changed leading horizontal whitespace with identical remaining bytes and safe token context. Treat indentation inside multiline strings, comments, macros or indentation-sensitive syntax conservatively as content. Refine changed lines by token or byte spans where this improves merge precision. Each replacement consists of a deletion and insertion or an exact pair of indentation spans. Keep display highlighting separate.

**Verification before extraction**

- Verify inventory, reconstruction, forest ownership and opposite-side one-to-one matches. Recompute name, position, parent, reorder and direct-change flags from their evidence.
- Sweep comparisons by path on both sides and reconcile them with direct ownership. Every interval must be covered once. Check that scripts consume declared parts monotonically with no omitted or repeated bytes. Check `Equal` by byte comparison. Execute each script to obtain the declared new source.
- Verify child placements, including unmatched wrappers and descendants, and all entry changes including empty paths and mode-only edits. Source coverage alone cannot detect a missing empty file.
- Only construct `VerifiedDiff` when all checks pass. Perfect coverage proves fidelity of representation. Check correspondence separately against manually labeled matches, forbidden pairs and cases requiring abstention.

### Comment comparison

Build a multiset of comment groups keyed by text after stripping indentation and markers. Consume each occurrence once for the content comparison. Compare owners and attachment independently to retain the [review evidence](../spec/review.md#comment-comparison) needed for recovery.

### Work bounds and reuse

Use per-run caches keyed by blob digest, language/dialect, grammar version, profile fingerprint and relevant options. Rebind local IDs and paths on every reuse. Parse distinct blobs in parallel, then assign IDs in sorted path and source order. Share B between comparisons and release parser trees after capturing features and protected spans.

For a two-way review, byte-identical, same-path entries can remain opaque after exact comparison if the view has no need for internal candidates. Keep metadata comparisons active. Expand these entries on demand for inspection, constraints, complete global evidence, collision checks and all transport or absence decisions. Never present a restricted search as an exhaustive one.

Target sparse retrieval proportional to entities times retained candidates. Measure actual postings and component sizes. Bound parser input, shingle storage, candidate postings, flow work, refinement and gap alignment by recorded policy. On oversized components use grouped uncertainty or a labeled approximate review. On oversized gap problems fall back to positional or one-sided exact fragments. Record where and why quality degraded. Preserve every source byte at every budget.
