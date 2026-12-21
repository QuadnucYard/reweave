# Reweave

Reweave helps a reviewer carry a change across a refactor. It finds declarations throughout a repository, shows what changed inside each one, and asks for decisions where the new layout leaves a choice.

## Everyday commands

```sh
reweave diff -r @
reweave diff -r feature --onto main
reweave move parse_expr --to src/expr.rs
reweave restore -r @ --only comment,doc
reweave jj analyze -r @
```

These examples describe the intended CLI. Previewing a change leaves source and history untouched. See the [CLI reference](spec/cli.md) for saving a plan, answering questions and applying a resolution.

## What the reviewer sees

Suppose a parser was split into `expr.rs` and `stmt.rs`. A pending change still edits the old `parser.rs`. A file-level conflict can hide three independent operations. Reweave recovers the original change and shows this result.

```text
Incoming changes     3 total     2 ready     1 needs placement
Target layout        parser.rs → expr.rs, stmt.rs

EDIT    parse_expr     expr.rs     read_expr() → read_checked()
REMOVE  parse_atom     expr.rs     unchanged since the base
ADD     parse_lambda   choose a destination
        left anchor    parse_expr in expr.rs
        right anchor   parse_stmt in stmt.rs

/// Parse a lambda expression.
fn parse_lambda() { read_lambda(); }
```

The reviewer can place the addition after `parse_expr` or choose a new file. If the target also changed `parse_atom`, the removal needs review independently. A confirmed identity tells us where to look. Authorization to delete requires a separate check.

[F07](spec/scenarios.md#f07) gives the complete inputs and both valid results. [F16](spec/scenarios.md#f16) reverses the roles so the split itself is incoming.

Reweave runs locally. Its guarantees concern exact source, explicit choices and verified effects within the captured scope. It cannot prove semantic equivalence, reconstruct unknowable historical identities or determine which module design the author prefers.

## Product specification

The [overview and requirements](spec/overview.md) define what users and agents can rely on. The [acceptance scenarios](spec/scenarios.md) show how to check those guarantees.

| User task | Behavior | Proposed implementation |
|---|---|---|
| Follow items and inspect lost source | [Review](spec/review.md) | [Comparison](implementation/comparison.md) |
| Recover a change across a refactor | [Transport and decisions](spec/transport.md) | [Planner](implementation/transport.md) |
| Move, restore or verify source | [Editing](spec/editing.md) | [Execution and verification](implementation/editing.md) |
| Understand and resolve a conflict | [JJ workflows](spec/jujutsu.md) | [JJ adapter](implementation/jujutsu.md) |
| Invoke commands and reuse their results | [CLI reference](spec/cli.md) | [Saved artifacts](implementation/artifacts.md) |

## Engineering and delivery

Start with the [architecture](implementation/architecture.md) for package boundaries and data flow. [Testing](implementation/testing.md) describes how to verify the contract. Implementation proposals may evolve while preserving the specification.

The [milestones](plan/milestones.md) map requirements to proposed work and release checks. The [decision record](plan/decisions.md) distinguishes accepted constraints, experiments, open questions and deferred work.
