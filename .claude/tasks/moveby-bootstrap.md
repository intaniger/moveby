# Task: moveby-bootstrap — the copied engine and binding build and test on their own

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_library-extraction.md (the moveby extraction board). -->

> **Paths (decision 54).** `packages/` and `.claude/tasks/` are this repository's (moveby). `apps/`, `docs/`
> and the other `.claude/` files are in `~/works/interactive-resume`, unless a line says otherwise. The
> decision list is `~/works/interactive-resume/docs/engine-library/10-decisions.md`.

## Summary

Decision 54 moves the extraction to this repository. On 2026-11-28 Claude copied `packages/wasm-engine`
and `packages/engine-binding` from interactive-resume at `663e262`, with `git archive` (this repository's
`59fcd30`). The engine already tests here: `cargo test` gives 314 passed, 0 failed, in both flavors. The
binding does not build here yet. In interactive-resume it gets its engine types, its `.glsl` loader and
its only test from that repository's workspace and from the studio. This RFC adds those three things
here, and nothing else. It also makes that one test green again: it is red at `663e262`. The cost: a
second copy of the workspace setup and of one test file.

---

## Context

**What the binding needs, and where interactive-resume gives it** (read on 2026-11-28):

| Need | Where interactive-resume gives it | Here |
|---|---|---|
| `@repo/wasm-engine` through `workspace:*` (`packages/engine-binding/package.json`) | the root `package.json`: `packageManager: bun@1.3.10`, `workspaces: ["apps/*", "packages/*"]` | no root `package.json`, no `bun.lock` |
| the engine's types, `dist/wasm_engine.d.ts` | `bun run build` in `packages/wasm-engine` (nightly `wasm-pack`, both flavors); `turbo.json` runs it before `check-types` | the build script is here; nothing runs it before a type check |
| a type check of the binding | each app's own `tsconfig` | no `tsconfig.json` for the binding |
| the binding's only test, the GL spy (528 lines) | `apps/studio/tests/webgl-buffer-upload.test.mts`, with `.glsl` as text (`apps/studio/bunfig.toml`) | none |

Three moved RFCs gate on the GL spy: `lib-core-and-layers` Phase 2, `lib-layer-composer` Phases 1–4, and
`lib-tagged-track` Phase 3.

**The GL spy is red at `663e262`** (measured 2026-11-28 in interactive-resume's `apps/studio`):

```
  bun test tests/webgl-buffer-upload.test.mts   →   4 pass, 10 fail (14 tests)
  10 × TypeError: engine.sky_parallax is not a function          the fake engine predates the sky pass
  with a sky_parallax stub (a throwaway copy)   →   5 pass, 9 fail
  9 × expect(received).toBe(expected), e.g. expected 4, received 6     the expected counts miss the sky pass
```

So the test fell behind `webgl.ts` when the sky pass landed. One stub is not enough: the expected call
counts must be worked out again.

**Foundations.** §6: the two build flavors decide which exports ship (`engine-build-flavors`). This RFC
keeps both build scripts as they are. It writes no engine sector.

---

## Decision

1. **A root `package.json`**: `private`, `packageManager: bun@1.3.10`, `workspaces: ["packages/*"]`,
   `devDependencies: { "typescript": "5.9.2" }`. These are interactive-resume's versions. No turbo: there
   are two packages, so the root scripts run the steps in order.
2. **Root scripts.** `build`: the engine's `bun run build`. `test`: `cargo test` in both flavors, then
   `bun test`. `check-types`: `build`, then `tsc --noEmit -p packages/engine-binding`.
3. **`packages/engine-binding/tsconfig.json`**: the flags that checked the binding in interactive-resume
   (studio → `nextjs.json` → `base.json`): `strict`, `noUncheckedIndexedAccess`, `isolatedModules`,
   `skipLibCheck`, `lib` ES2022 + DOM, `moduleResolution: "bundler"` with `module: "ESNext"`,
   `target: "ES2022"`, `noEmit`. It checks `src/**/*.ts` and `src/glsl.d.ts`.
4. **The GL spy moves with the binding.** Copy it at `663e262` to `packages/engine-binding/tests/`, and add
   a root `bunfig.toml` with `[loader] ".glsl" = "text"`.
5. **The GL spy is green again by reasoning, not by copying the output.** Add `sky_parallax` to the fake
   engine. For each failing count, derive the new number from `webgl.ts` (the sky pass's own calls), and
   write the derivation in a comment beside it. A number that cannot be derived stops the phase.
6. **The package names stay** `@repo/wasm-engine` and `@repo/engine-binding`. `lib-package` makes the one
   package `@i7r.tech/moveby`.

---

## Architecture / Design

### Options considered

| Option | Cost | Verdict |
|---|---|---|
| **A bun workspace with interactive-resume's versions (chosen)** | nothing new | the copy behaves as it did there |
| An npm or pnpm workspace | a second package manager across the two repositories | no gain |
| Keep turbo | one more dependency for two packages | not needed now; it can come back |
| New binding tests in place of the GL spy | new work; the gates of three RFCs name the GL spy | rejected |
| Copy the GL spy red, and fix it later | the first gate that needs it fails for a reason that is not its own | rejected |

---

## Implementation Plan

### Phase 1 — the workspace and the type check

1. The root `package.json`, `bun install`, `bun.lock`. The binding's `tsconfig.json`.
2. **Test gate (objective):** `bun run build` writes `dist/` and `dist-core/` (nightly `wasm-pack`);
   `bun run check-types` is green; `cargo test` gives 320 passed in both flavors (314 at `663e262`, plus
   the 6 tests of `lib-baseline-gate`).
3. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must answer
   it correctly to reach `verified:1`.

### Phase 2 — the GL spy

1. Copy the test, add `bunfig.toml`, and make it green as Decision 5 says.
2. **Test gate (objective):** `bun test` gives 14 pass, 0 fail. Each changed number has its derivation in a
   comment.
3. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must answer
   it correctly to reach `verified:2`.

---

## Requirements

### Functional

- [x] From a clean clone, `bun install && bun run build && bun run test && bun run check-types` is green.
- [x] No file under `packages/*/src` changes.

### Non-functional

- [x] No runtime dependency is added.

---

## Non-goals

- **A remote, CI, or a publish.** Tiger's call.
- **The studio's other tests** (`clip`, `fields`, `objects` …). They test the studio, not the binding.
- **Fixing interactive-resume's own GL spy.** It is red there too. That is a feature-board matter.
- **Porting fixes** that land in interactive-resume after `663e262` (the board's drift note).

---

## Open Questions

*None.*

---

## Constraints

- **Core Principle 1:** no graphics or runtime library is added.
- **Real gates** (`feedback_scoped_commit_in_shared_tree.md`): `tsc --noEmit` and the test runner, not the
  runner only.
- **A test number is a claim** (`feedback_derived_number_inherits_its_premise.md`): derive it, never copy it
  from the actual output.

---

## Sub-tasks

**ST1 — the fake engine's missing method.**

```ts
// in makeFakeEngine(): webgl.ts calls engine.sky_parallax() every frame since the sky pass landed.
sky_parallax: () => 0,
```

---

## Build notes

**Phase 1 (2026-11-28).** `bun run check-types` is green. It builds both flavors and then runs `tsc`.
`dist-core/wasm_engine_bg.wasm` is 144 469 bytes. `cargo test`: 320 passed, 0 failed, in both flavors.
`bun install --frozen-lockfile` reports no change.

- `bun.lock` starts from interactive-resume's lockfile at `663e262`. `bun install` removed what this
  workspace does not use. So `react` stays 19.2.8, although `package.json` says `latest`. The root name in
  the lockfile was edited to `moveby`.
- The type-check flags are more than the plan first listed (Decision 3). A looser check could pass code
  that fails in the app.
- The root `.gitignore` already ignores `node_modules/`.

**Phase 2 (2026-11-28).** `bun test`: 14 pass, 0 fail. The untouched copy gives 4 pass and 10 fail, as
the Context says. On a clean clone, `bun install --frozen-lockfile`, `bun run build`, `bun run test` and
`bun run check-types` are all green. The self-import `@repo/engine-binding/webgl` resolves, and the
`.glsl` loader gives the source text.

- Two assertions passed for the wrong reason after the sky pass landed. "Scenery draws after the sky
  overpaint" was satisfied by the sky's own draw. "Text uses `depthMask(false)`" was satisfied by the
  sky's `false`. Both are exact now. Two temporary breaks of the binding (scenery drawn before the
  overpaint, and no `depthMask(false)` in the text pass) left the old assertions green and turn the new
  ones red.
- The spy's `ops` timeline now also records texture binds. That is how the first of the two assertions
  tells the scenery's draw from the sky's.

**Deferred comprehension questions (debt D).** Tiger deferred them by executive order on 2026-11-28.
`approved` needs every one passed.

- **D3 (Phase 1).** A clean clone runs `bun install`, then `tsc --noEmit -p packages/engine-binding` with no
  build. What error comes out, and why does the workspace link alone not prevent it?
- **D4 (Phase 2).** The GL spy's canvas is 600 px high. For which values of the fake `horizon_ndc_y` is the
  road-only test's `depthMask` list empty? Name the line that causes it.

---

## References

| Topic | File |
|-------|------|
| The copy | this repository's `59fcd30` |
| Decision 54 | `~/works/interactive-resume/docs/engine-library/10-decisions.md` |
| The workspace today | interactive-resume `package.json`, `turbo.json`, `apps/studio/bunfig.toml` |
| The GL spy | interactive-resume `apps/studio/tests/webgl-buffer-upload.test.mts` @ `663e262` |
| The engine's build scripts | `packages/wasm-engine/package.json` |
| Build flavors | `.claude/tasks/engine-build-flavors.md` (interactive-resume); `ENGINE_FOUNDATIONS.md` §6 |
