# Task: lib-ci — the workflow that calls the gates this repository already has

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_library-extraction.md (the moveby extraction board), row 15. -->

> **Paths (decision 54).** `packages/` and `.claude/tasks/` are this repository's (moveby). The decision
> list is `~/works/interactive-resume/docs/engine-library/10-decisions.md`.

## Status — latest (2026-12-02)

`proposed`, drafted at Tiger's word ("Draft a new task to setup CI is good", decision 99). Nothing is
built. Open Questions OQ1–OQ5 wait for answers before T3.

## Summary

This repository has no CI. Every gate runs on Tiger's machine. `lib-package` (row 13) ships a prebuilt
`.wasm` that only the pinned ship recipe builds (decision 99), and its pack check packs a tarball. This
row adds the GitHub Actions workflow that calls the same commands on a runner, so a push proves the
gates on a clean checkout. It is the option (a) that decision 99 keeps possible. **The cost:** new
infrastructure — a runner that matches the goldens' platform, and a key for the private compiler
dependency.

## Context

- No `.github/` exists. The gates today (`CLAUDE.md` §10, the test table): `bun run test` (the three
  Rust flavors, then the bun tests, which need `build:stable` once), `test:wasm`, `cargo clippy`,
  `bun run check-types`.
- The goldens of `lib-baseline-gate` compare digests and have no skip guard
  (`packages/wasm-engine/tests/baseline_test.rs:39`). They pass only on macOS arm64 with rustc 1.94
  (`CLAUDE.md` §10). An `ubuntu-latest` runner shows them red.
- The ship build needs the pinned nightly (`nightly-2025-10-27`) with `rust-src`
  (`packages/wasm-engine/package.json`, `build:*`; decision 99).
- `packages/moveby-build/package.json` depends on moveby-lang through `git+ssh` (decision 87), so
  `bun install` on a runner needs a key that can read that private repository.

## Decision

1. **One workflow, `.github/workflows/ci.yml`.** It runs the existing gate commands. It changes none of
   them: the commands are the contract, the workflow is a caller (`feedback_ci_non_interactive_not_yes`
   — name every target, never `--yes`).
2. **The runner is macOS arm64 with rustc 1.94 pinned,** so the goldens run as written. *(OQ1 weighs
   the ubuntu alternative.)*
3. **The ship build and the pack check run in a second job,** after the gates (decision 99 keeps them
   callable; `lib-package` Phase 1's gate consumes the number).

## Implementation Plan

### Phase 1 — the gates job

1. The workflow: checkout, bun 1.3.10, rustc 1.94, the clippy and `rust-src` components, `bun install`,
   then `bun run --cwd packages/wasm-engine build:stable`, `bun run test`, `cargo clippy` in the three
   flavors, `bun run check-types`.
2. **Test gate (objective):** the workflow is green on a push that changes no code (the
   clean-checkout proof). Its log names each gate and its test count.
3. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must
   answer it correctly to reach `verified:1`.

### Phase 2 — the ship job

1. A second job: the ship build (`build:full`, `build:core`, `build:tooling` with the pinned nightly),
   then the pack check of `lib-package` Phase 1.
2. **Test gate (objective):** the ship job is green, and its log prints the core `.wasm` size within
   the budget of `lib-package` Decision 8.
3. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must
   answer it correctly to reach `verified:2`.

## Requirements

### Functional

- [ ] A push to `main` runs the gates on a clean checkout, with no gate command changed.
- [ ] The goldens run on the runner; they are not skipped.
- [ ] The ship build and the pack check run in their own job.

### Non-functional

- [ ] The workflow names every tool version it needs: bun 1.3.10, rustc 1.94, `nightly-2025-10-27`,
      wasm-pack 0.15.1.
- [ ] No secret is read that the job does not need.

## Non-goals

- **Publishing from CI.** The publish is Tiger's (`lib-package` Non-goals; decision 91).
- **A change to any gate command.**
- **Coverage, benchmarks, or a matrix of runners.**

## Open Questions

**OQ1 — the runner.**
| Option | Cost |
|---|---|
| (a) `macos-14` (arm64), rustc 1.94 | the goldens run as written. Hosted macOS minutes bill at a higher multiplier than Linux (GitHub docs, "About billing"; verify at Phase 1) |
| (b) `ubuntu-latest`, the goldens skipped | cheap. The gate of record never runs on CI |
| (c) Both: Linux for the bulk, macOS for the goldens only | two jobs to keep green |

**OQ2 — the events.** (a) Push to `main` only. (b) Every pull request too. (c) A weekly schedule as
well, so a rotting checkout shows.

**OQ3 — the ship job's trigger.** The nightly build-std build takes minutes, and the runner downloads
the toolchain each time. (a) Every push. (b) Only when `packages/wasm-engine/**` changed (a path
filter). (c) Never on CI; the ship build stays local (decision 99's letter), and the job runs the pack
check only.

**OQ4 — the key for the private dependency.** `bun install` pulls moveby-lang over `git+ssh` (decision
87). (a) A read-only deploy key as a repository secret. (b) A fine-grained personal access token.
(c) First check which gates actually install it; a job that never resolves the name needs no key.

**OQ5 — caching.** (a) None: simple, slower. (b) A Rust cache and bun's install cache: faster, two more
moving parts.

## Constraints

- **The gates are the contract.** The workflow calls the commands of `CLAUDE.md` §10 as they are.
- **The goldens never bless on CI.** `GL_GOLDEN_BLESS` stays unset there.
- **`test ✓` is never deferrable** (`CLAUDE.md` §4.3 R3): a red gate on the runner is a red gate.

## References

| Topic | File / URL |
|-------|-----------|
| Decision 99 keeps this row possible | `docs/engine-library/10-decisions.md` |
| The goldens' platform | `packages/wasm-engine/tests/baseline_test.rs:39`; `CLAUDE.md` §10 |
| The gate commands | `CLAUDE.md` §10, the test table |
| The private dependency | decision 87; `packages/moveby-build/package.json` |
| The pinned nightly | decision 99; `packages/wasm-engine/package.json`, `build:*` |
| The pack check this row calls | `.claude/tasks/lib-package.md`, Phase 1 |
