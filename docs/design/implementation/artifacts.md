# Saved artifacts and wire encoding

**Proposed implementation** · [Requirements R07–R11, R16](../spec/overview.md#requirement-index) · [Design decisions](../plan/decisions.md)

[Transport](../spec/transport.md) defines identity, portability and the lifetime of each decision. The [CLI output contract](../spec/cli.md#output-and-retrieval) covers externally consumed reports. This proposal describes the storage of reusable bundles and the validation needed before reuse.

## Artifact boundaries

| Value | Immutable inputs and minimum contents | Validity |
|---|---|---|
| `Patch` | B and C inventories, source layouts, strict continuations, ambiguity groups, exact comparisons, structural placements, entry changes, original operations, dependencies and blobs | Independent of target |
| `Plan` | Patch and T, target mapping, policy and constraints, one disposition per operation, guards, evidence, alternatives and proposed edit groups | Bound to one target and policy |
| `Decisions` | Full plan digest, unique operation or choice keys and typed answers, including any replacement payloads | Bound to that exact plan |
| `ResolvedPlan` | Validated decisions, recomputed dispositions, final layout, nonoverlapping edits and effect predicates | Constructible only with no unresolved obligations |
| `Receipt` | Patch, plan and decision digests, T and actual result digests, outcomes, checks, before-images, applied ranges and inverse | Bound to one execution and exact result |

Use versioned JSON manifests at `<bundle>/manifest.json` with raw blobs in `<bundle>/blobs/<64 lowercase hex digits>`. A plan includes the patch record and every referenced blob, including target evidence. Embedding by digest deduplicates common data. A receipt must retain what it needs for independent inversion. A decisions file may use inline base64 for replacement bytes with a digest and length. Bundles contain source code. Keep them outside captured and tracked trees and restrict permissions to the caller.

### Wire rules

- Each envelope carries `kind`, `schema_major`, `schema_minor`, `digest` and `body`. Record engine, grammar, profile, matching, normalization, edit and scope policies separately from the wire version. Changing a threshold changes policy identity. A compatible reader must understand every field that affects execution.
- Use BLAKE3 over domain-separated canonical bytes. For a record, hash a length-prefixed ASCII domain including the major version and the canonical UTF-8 JSON body. Use sorted object keys, no insignificant spaces, minimal decimal integers, deterministic string escaping and no floats. Sort sets by canonical keys. Retain order for layouts, scripts, anchors and signed terms. Hash raw blobs directly. Never hash the enclosing digest into itself.
- Use zero-based half-open `u64` byte ranges. A durable locator includes tree digest, component-preserving relative path, range, source kind and slice digest. Store UTF-8 paths directly where possible and use tagged base64 components otherwise. Reject ambiguous encodings. Line numbers are derived display data. Dense entity IDs are local to their encoded snapshot and need a side and lookup table.
- Snapshot records include scope, sorted entries with kinds, modes, blob lengths and hashes, and a tree digest. Keep absolute paths, timestamps, temporary filenames, color choices and presentation filters out of identity.
- Compute operation IDs from a versioned domain, B/C identities, operation kind, original coordinates and placements, exact old/new payload digests and a deterministic ordinal among identical origin records. Sort by original source position and local effect key before assigning ordinals. Use temporary indices to resolve dependencies after IDs exist. No target location, disposition or display rank contributes. Require full IDs in files. Interactive prefixes must be unique.
- Recompute the patch digest over its complete body. The plan digest includes the patch digest, T, target policy, constraints, evidence and proposed effects. Bind JJ plans to the captured history context as well. Decisions refer to the unchanged plan. A derived resolution binds the plan plus the canonical decision digest. Never let decisions participate in their own binding.
- Reject duplicate JSON keys, unknown required semantics, unsupported major versions, malformed paths, missing blobs, digest or length mismatches, overflows, out-of-bounds spans, duplicate IDs, dangling links, inconsistent coverage and invalid anchors. Rebuild executable effects from validated source records and decisions. A digest detects drift and does not authorize an arbitrary filesystem edit.
- Default to a complete portable export. An explicit thin patch may omit blobs obtainable from the named immutable B. Declare every omission and require the exact base before materializing or replaying it. Never implicitly fetch from a network, a current checkout or a different base.

### Decision body

This example is a `decisions` envelope body. Digest values are illustrative. The new path is relative to the target root.

```json
{
  "plan": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "answers": [
    {
      "operation": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
      "question": "placement",
      "choice": {
        "kind": "new_file",
        "path": "src/lambda.rs",
        "mode": "regular",
        "expect": "absent"
      }
    }
  ]
}
```

Key answers by the full operation ID and question, or by a mutually exclusive identity group and question. Enumerate valid questions in the plan. Existing placements use `kind: gap` with target parent, ordered left and right locators and a gap fingerprint. A replacement specifies the exact target locator, replacement bytes, length, digest and reason. A removal names the reviewed target preimage. A drop carries a reason. Identity constraints contain the ordered pair of source locators and a required, forbidden or explicitly separate relation. Reject inconsistent answers or unknown discriminants before lowering.

A plan row stores an operation ID, a disposition, machine-readable reason codes, evidence locators, affected dependencies and any questions. Each question contains a stable key, allowed answer kinds and candidate anchors or alternatives. The plan digest binds this entire set. A refreshed plan must be issued if answers expose new questions outside that set.
