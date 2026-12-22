# Reweave

Start with the [design index](docs/design/README.md). Read the [requirements](docs/design/spec/overview.md#requirement-index) and the workflow relevant to the task. The specification defines observable behavior. Implementation documents describe proposed approaches. Check the [decision record](docs/design/plan/decisions.md) for accepted constraints and open questions.

| Task | Product behavior | Engineering guidance |
|---|---|---|
| Inspect or compare source | [Review](docs/design/spec/review.md) | [Comparison engine](docs/design/implementation/comparison.md) |
| Extract, transport or resolve changes | [Transport](docs/design/spec/transport.md) | [Planner](docs/design/implementation/transport.md) |
| Move, restore, apply or verify | [Editing](docs/design/spec/editing.md) | [Execution](docs/design/implementation/editing.md) |
| Handle JJ conflicts and history | [JJ workflows](docs/design/spec/jujutsu.md) | [JJ adapter](docs/design/implementation/jujutsu.md) |
| Change commands, reports or saved data | [CLI reference](docs/design/spec/cli.md) | [Architecture](docs/design/implementation/architecture.md) and [artifacts](docs/design/implementation/artifacts.md) |

Use the [milestone coverage table](docs/design/plan/milestones.md#coverage-and-release-controls) to find related work and checks. Keep shared examples in [acceptance scenarios](docs/design/spec/scenarios.md) and reference them by ID. The [test harness](docs/design/implementation/testing.md) describes fixtures, independent checks and commands for available build targets.

## Workspace checks

Format with `cargo +nightly fmt --all` so rustfmt groups standard library, external and local imports and merges imports from each crate. Keep builds, tests and Clippy on stable Rust.

Cargo defaults to `reweave-cli`. Use `cargo test --locked --workspace` to cover all crates. Keep executable smoke tests in `crates/reweave-cli/tests/` so Cargo supplies `CARGO_BIN_EXE_reweave` directly.

Document public Rust items. The workspace enables `missing_docs` and [CI](.github/workflows/ci.yml) treats warnings as errors. Use `cargo depform check` for dependency changes, `cargo stylecheck` for source and manifest layout, and `typos` for spelling.
