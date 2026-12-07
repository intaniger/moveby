# Task: lib-ci — the workflows that call this repository's gates, and publish the package when Tiger cuts a release

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_library-extraction.md (the moveby extraction board), row 15. -->

## Status — latest (2026-12-07)

`implemented` (3 of 3). Phases 1, 2 and 3 are built and gated. **Phase 3 — the first release:**
The agent made the bump commit `f590034` (`0.21.4-ywc`) at Tiger's word, and Tiger published the
prerelease `0.21.4-ywc` (tag `0.21.4-ywc`, on `f590034`). The `release` run
`47693657584` is green: the tag guard passed (`tag: 0.21.4-ywc, package.json: 0.21.4-ywc`), the
OIDC tripwires passed, the log printed `publishing 0.21.4-ywc with dist-tag ywc`, npm printed
`Publishing to https://registry.npmjs.org/ with tag ywc and public access` and
`+ @i7r.tech/moveby@0.21.4-ywc`, wall 3m35s. **The test gate holds:** `npm view
@i7r.tech/moveby@0.21.4-ywc` answers (`repository.url` = `git+https://github.com/intaniger/moveby.git`),
and `npm dist-tag ls` shows `ywc` → `0.21.4-ywc` and `latest` → `0.21.3-ywc` (unchanged; Decision 9).
The registry holds six versions. npm publishes through **trusted publishing**, so no token existed
at any point of the run. T8 is Tiger's to ask for.

**The tag became the only version — owner-directed, 2026-12-07 (Decision 3).** Two releases stopped
at the old guard: `0.21.4` (run `47694551761`) and `0.21.5` (run `47739259368`). Each tagged commit
still held `0.21.4-ywc`. Tiger ordered: "make package.json always agree with tag of the release", and
picked "Tag only" from a menu of three. The repository now holds the placeholder `0.0.0-dev`. The
workflow writes the tag into `package.json`. The first release after this change is its first run on
a real tag. D99 is booked.

**Trusted publisher.** Tiger registered it on 2026-12-07 as "Pending validation", with a two-day
window (to 2026-12-08 19:32 UTC). The first successful OIDC publish is the validation (npm docs,
"Trusted publishing"); the publish landed on 2026-12-06 19:48 UTC by the runner's clock, inside the
window. The card's status flip is Tiger's to confirm: the agent cannot read it.

**Auth changed — owner-directed, 2026-12-07 (Decision 8).** The token plan is gone. Tiger added the
trusted publisher for `intaniger/moveby` + `publish.yml`. `cd5f8c8` follows: the job gains
`id-token: write`; `setup-node` loses `registry-url` (its placeholder `_authToken` could shadow
OIDC); npm is pinned at 11.21.3 (the docs ask for npm 11.5.1 or later and Node 22.14.0 or later;
Node 22 ships npm 10); a tripwire step fails the run, a dry run included, when the id-token
permission is missing or a token is configured; `NPM_TOKEN` is gone from the file. The repository
holds no secret (`gh secret list` is empty) and no `.npmrc`. This replaces the earlier
"create `NPM_TOKEN`" request. D89 is re-authored for the new mechanism; the old question assumed the
token. Phase 2's `verified:2` stood on run `47690496275` with the old file. **The dry run
`47692493509` of `cd5f8c8` re-verifies it:** green end to end, node v22.23.5 and npm 11.21.3 in
the log, `OIDC tripwires ✓ (id-token available, no token configured)`, ship core 144 065 B, 26
tarball members, `vite: ok` / `plain: ok` / `publish: dry-run ok`, the publish step skipped, wall
3m20s.

**`repository` field — added by Tiger's word, 2026-12-07.** The npm docs say `repository.url` in
`package.json` "must exactly match your GitHub repository"; the field was absent. It now reads
`git+https://github.com/intaniger/moveby.git` with `directory: packages/moveby`. Whether npm
enforces the match when no provenance is generated (a private source repository) stays unverified,
so the field removed the risk instead of testing it; the first publish succeeded with it. The
package's 7 pack and type tests pass and `npm pack --dry-run` shows 26 files and no warning. The URL
shows on the public package page.

**T3 + T4 by Tiger's executive order + T5 WAIVER** ("TAKE OFF CLEARANCE … EVERY Phases
CONTINUOUSLY WITHOUT T5 gates interruption", citing `CLAUDE.md:167`; R8 on `OQ = ∅`), standing T5
deferral — every phase advanced on its test gate alone; D88, D89 and D90 booked (the board's §5).
D90 asks: the release run printed `publishing 0.21.4-ywc with dist-tag ywc`. Which `case` pattern
picked `ywc`, and which version string would pick `latest`?

**Base, recorded at `2101e11` before the first edit:** 810 Rust (270 × 3 flavors), 77 wasm
(46 + 16 + 15), 315 bun / 0 fail (21 files), clippy 0 ×3 flavors with `-D warnings`, `.d.ts`
`d642230b…` (full) / `06974cae…` (core) / `846e3d93…` (tooling), `.wasm` 226 034 / 179 179 /
65 278 B (stable flavor), `check-types` exit 2 — TS2345 at `packages/moveby-build/src/scene.ts
(173,37)`, the named red leg.

**Phase 1 — `verified:1`.** The red line fixed: one cast, `new WebAssembly.Module(bytes as
BufferSource)` — TS 5.9's DOM lib names `ArrayBufferView<ArrayBuffer>` under `BufferSource`,
while a file read gives `Uint8Array<ArrayBufferLike>`; `bun run check-types` green after it. The
workflows' actions are pinned by SHA from `git ls-remote`, not guessed: checkout v7.0.1
(`3d3c42e5…`), cache v6.1.0 (`55cc8345…`), setup-node v7.2.0 (`8fccf151…`). Three CI runs:
47688908936 red — the macOS runner could not resolve `bun.sh` (rustup and crates.io had
resolved); bun now installs from the npm registry (`npm install -g bun@1.3.10`). 47689319619
green, but the wall-time line printed `0m0s` — each `run:` step is a fresh bash, so `SECONDS`
measured the step itself; a start marker written by the first step replaced it. **47690052711
green with the full gate evidence: 810 Rust / 77 wasm / 315 bun, clippy ×3 flavors,
`check-types`, wall time 3m9s** (job duration 3m16s, warm cargo store on the M1 runner; the
cached `wasm-pack` skipped its from-source compile).

**Phase 2 — `verified:2`.** The `workflow_dispatch` dry run 47690496275 green end to end: the
tag guard skipped on dispatch (as designed), the gates, the ship package build, the smoke. The
report printed **ship core 144 065 B** (the `0.21.3-ywc` shipped recipe, reproduced on CI) and
**26 tarball members**. The smoke closed with `vite: ok`, `plain: ok`, `publish: dry-run ok` —
the run's last npm command. The publish step was skipped, and the registry is untouched
(`latest` still `0.21.3-ywc`).

**Departures from the plan's letter, all agent folds before or during the build:**

- The Phase 1 step list gained `bun run --cwd packages/moveby build` — the pack, comments and
  type tests of `bun test` read the package's own `dist/` and `bin/`; `bunfig.toml` names it as
  their prerequisite — and the `wasm32-unknown-unknown` target on both toolchains (the
  `build:stable` wasm-pack legs need it). Corrected in the Implementation Plan before the build.
- `timeout-minutes: 90` (ci) and `120` (publish): a hung run stops. macOS minutes are the cost
  driver, and a hung run burns them.
- bun installs from the npm registry, not bun.sh (the runner's DNS flaked on bun.sh; the registry
  is the network path every other step already trusts).
- The wall clock: a start marker at the job's first step, read by the last step (the `SECONDS`
  form was per-shell and printed `0m0s`).
- The push went over SSH: the gh OAuth token lacks the `workflow` scope, so HTTPS refused a push
  that adds workflow files.

**Phase 3 — `verified:3`.** The release run `47693657584` published `@i7r.tech/moveby@0.21.4-ywc`
under `ywc` (see above). One departure from the plan's letter: the version-bump commit was the
agent's, at Tiger's word ("make the version-bump commit: `0.21.4-ywc`"); the release itself was
Tiger's act.

## Summary

This repository has no CI. Every gate runs on Tiger's machine. Every publish runs by Tiger's hand.
This row adds two GitHub workflows.

- `ci.yml` calls the gates on a push to `main`. A clean checkout proves them.
- `publish.yml` runs when Tiger publishes a release (https://github.com/intaniger/moveby/releases/new).
  It re-proves the gates on the tagged commit, builds the package with the ship recipe, runs the
  smoke, and calls `npm publish`.

The release stays Tiger's decision. The npm token stays Tiger's property. The workflow is only the
executor.

**The cost:** new infrastructure. A hosted macOS arm64 runner (the goldens demand it) at about ten
Linux minutes per minute in this private repository. An npm token held as one repository secret. And
one release ritual: push, then cut the release. The release's tag is the version.

## Context

**The gates today.** `CLAUDE.md` §10 holds the test table. `bun run test` (the three Rust flavors,
then the bun tests; the bun tests need `build:stable` once). `bun run --cwd packages/wasm-engine
test:wasm` (the JS-boundary tests, three flavors). `cargo clippy` (no new warning is accepted).
`bun run check-types` (it builds the engine with the pinned nightly, then runs two `tsc` legs). No
workflow calls any of them today.

**The goldens pin the platform.** The digests of `lib-baseline-gate` have no skip guard
(`packages/wasm-engine/tests/baseline_test.rs:39`). They pass only on macOS arm64 with rustc 1.94
(`CLAUDE.md` §10). Tiger's default toolchain is `1.94.1` (verified 2026-12-07). A Linux runner shows
the gate red. Skipping the goldens is not an option (Constraints).

**One gate is red at the base.** `check-types` fails today: `packages/moveby-build/src/scene.ts(173,37)`
raises TS2345. The defect is known (the board's `moveby-build` row, 2026-12-02; still present at
`4e02fd8`, the 2026-12-07 session log). A workflow that calls `check-types` is red on day one until
the line is fixed. This row fixes it, in Phase 1 (Decision 6).

**The publish today.** Tiger does it by hand: bump `packages/moveby/package.json`, commit, `bun run
--cwd packages/moveby build`, `bun run packages/moveby/scripts/smoke.mts` (two projects in a temp
folder, Chrome, the npm registry, closed by `npm publish --dry-run`), then `npm publish`. The registry
holds five versions today, all with the `-ywc` suffix; `latest` points at `0.21.3-ywc` (verified
2026-12-07). The repository has no git tag yet.

**The release event.** The `release` event carries activity types (`published`, `created`,
`prereleased`, `released`, …). Three notes from the GitHub docs (read 2026-12-07):

- Draft releases fire nothing for `created`. A draft that gets published fires `published` once.
- `prereleased` does not fire for prereleases published from drafts. `published` does. "If you want a
  workflow to run when stable and pre-releases publish, subscribe to `published`."
- On a `release` event, `GITHUB_REF` is `refs/tags/<tag_name>` and `GITHUB_SHA` is the last commit in
  the tagged release. `actions/checkout` therefore lands on the tagged commit. The gates and the
  build run on the exact bytes the tag names.

**The flow:**

```
Tiger                GitHub                      runner                       npm
  │ push to main       │                            │                           │
  ├───────────────────►│ push event                 │                           │
  │                    ├── ci.yml ─────────────────►│ the gates                 │
  │                    │                            │ build:stable, test,       │
  │                    │                            │ test:wasm, clippy,        │
  │                    │                            │ check-types               │
  │                    │                            │                           │
  │ releases/new       │                            │                           │
  │ (tag v0.21.4-ywc)  │ release published          │                           │
  ├───────────────────►├── publish.yml ────────────►│ the tag → package.json    │
  │                    │ GITHUB_REF = the tag       │ the gates, again          │
  │                    │                            │ the ship build + the pack │
  │                    │                            │ the smoke (Chrome)        │
  │                    │                            ├── npm publish ───────────►│
  │                    │                            │   OIDC identity token     │
```

**The runner.** The `macos-15` arm64 image holds Google Chrome 158, Node 22, and rustup (image
`20261130.0572.1`, read 2026-12-07). It does not hold wasm-pack or rustc 1.94; the workflow installs
both. In a private repository, standard runners draw from the plan's included compute: a macOS minute
costs `$0.062`, a Linux minute `$0.006` (about 10×). The publish job runs rarely. The push job runs on
every push. The cost concentrates there.

## Decision

1. **Two workflow files.** `.github/workflows/ci.yml` answers a push to `main` and a hand-started
   dispatch. `.github/workflows/publish.yml` answers published releases and a manual dry-run
   dispatch. One file for both was rejected: the two triggers and the two permission sets would share
   one `on:` block and job-level `if:` gates. Pull-request and schedule triggers were rejected too:
   this solo repository pushes straight to `main`, and a schedule is scope creep. **Cost:** a rotting
   dependency between pushes shows only at the next push.
2. **The trigger is `release: types: [published]`.** It covers a release published straight, a draft
   published later, a stable release, and a prerelease. The GitHub docs recommend exactly this for
   "stable and pre-releases".
3. **The tag is the only version.** `packages/moveby/package.json` holds the placeholder `0.0.0-dev`
   in the repository. On a release, the workflow writes the tag into that file before any build. A
   leading `v` is optional: the step strips one `v`. A tag that is not a version (`0.21`, `0.21.05`)
   refuses the run. The repository holds no real version, so it cannot drift from the registry. Three
   other forms were rejected. A guard that compares a committed version with the tag: a forgotten
   bump stopped two releases. A commit back to `main` after the publish: the job would need
   `contents: write`, and the tagged commit would still hold the previous version. A local release
   command: a release from the GitHub page could still disagree. **Cost:** the repository does not
   show the current version; read the releases page or `npm view`. No second number checks the tag: a
   valid but wrong tag publishes, and npm never takes the same version twice.
4. **The publish job re-proves the gates on the tagged commit**, then builds, smokes, and publishes.
   A release may name a commit whose push-run was never watched. The publish is the act with the
   widest blast radius. The cheaper form — build and smoke only, gates trusted from the push run —
   was rejected: the release would ship on a red or absent proof. **Cost:** a full macOS run per
   release (rare; ~$1.5–2.5 at list price).
5. **The runner is `macos-15` (arm64) for both workflows.** The goldens decide it (Constraints).
   Linux was rejected: it would skip the goldens, and the constraints refuse that. A split (Linux
   for the bun legs, macOS for the Rust legs) was rejected: the Rust build dominates the wall time,
   so the saving is small. **Cost:** every minute costs about ten Linux minutes (`$0.062` vs
   `$0.006`) in this private repository. Phase 1's gate prints the run's wall time, so the cost is
   measured, not guessed.
6. **The red `check-types` line is fixed by this row, in Phase 1.** One line at
   `packages/moveby-build/src/scene.ts(173,37)` — a cast or an equal one-line change; the least
   invasive form wins. Waiting for another row was rejected: Phase 1 would be red on day one.
   **Cost:** the write-set gains one line in the `build` sector (row 11's file).
7. **Caching: `actions/cache` on the cargo and bun stores, keyed by the lockfiles.** First-party, so
   the "only `actions/*`" rule holds. No cache was rejected: simple, but with minutes at ~10×, every
   saved minute is ten Linux minutes. **Cost:** two cache paths to keep honest.
8. **No npm credential is stored: npm publishes through trusted publishing (OIDC).** The registry
   holds a trusted publisher entry for `intaniger/moveby` + `publish.yml` (Tiger's act, 2026-12-07).
   The job asks GitHub for a short-lived identity token (`id-token: write`), and npm trades it for a
   publish credential. No secret, nothing to expire or leak. A granular `NPM_TOKEN` (the first
   draft) and a classic automation token were rejected: both are a stored credential. **Cost:**
   `id-token: write` covers every step of the job, not only the publish step (a permission cannot
   scope to one step; a second job would need a hand-off of the built tarball and a second macOS
   run). npm is a pinned tool (11.21.3) to keep current. The entry validates only on the first
   real publish, within two days of its creation, and a dry run cannot test it.
9. **The dist-tag follows the version form.** A prerelease-suffix version (`0.21.4-ywc`) publishes
   with `--tag ywc`. A full version (`0.22.0`) publishes with `--tag latest`. Tiger chose this on
   2026-12-07 (OQ1 = b; decision 117). **Cost:** `latest` stays at `0.21.3-ywc` — itself a
   prerelease format, by Tiger's own hand — until the first full version ships. A plain
   `npm install @i7r.tech/moveby` does not move with the `-ywc` releases; they sit behind
   `@ywc`.
10. **Decision 91 is amended, not broken.** The publish stays Tiger's act. The act moves from the
    terminal to the release page. A decision row records the amendment at fold time.

## Implementation Plan

### Phase 1 — the gates workflow (`ci.yml`)

1. Record the base at the current commit: the test counts, the `.d.ts` digests, the `.wasm` sizes
   (the board's standing rule). The record names the red `check-types` leg.
2. Fix the one red line: `packages/moveby-build/src/scene.ts(173,37)`, TS2345 — one line, the least
   invasive form. `bun run check-types` turns green.
3. Write `.github/workflows/ci.yml` (it also answers `workflow_dispatch`, for a hand-started proof):
   `permissions: contents: read`; checkout; rustup with `1.94.1` as default (plus `clippy` and the
   `wasm32-unknown-unknown` target — the `build:stable` legs of wasm-pack need it) and
   `nightly-2025-10-27` (plus `rust-src` and the same target); wasm-pack `0.15.1`
   (`cargo install --locked`); bun `1.3.10`; `bun install`; `bun run --cwd packages/wasm-engine
   build:stable`; `bun run --cwd packages/moveby build` (corrected 2026-12-07: the pack, comments
   and type tests of `bun test` read the package's own `dist/` and `bin/`; `bunfig.toml` names it as
   their one-time prerequisite; the ship recipe runs the nightly `build:core`); `bun run test`;
   `bun run --cwd packages/wasm-engine test:wasm`; `cargo clippy --all-targets` in the three flavors
   with `-D warnings` (the "no new warning" rule made machine-checkable); `bun run check-types`.
   `actions/cache` on the cargo and bun stores, keyed by `Cargo.lock` and `bun.lock`.
4. Only first-party `actions/*`, each pinned. No secret is read.
5. **Test gate (objective):** the workflow is green on a push that changes no code. Its log names each
   gate and its test count, and prints the run's wall time.
6. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must
   answer it correctly to reach `verified:1`.

### Phase 2 — the publish workflow, proven dry (`publish.yml`)

1. Write `.github/workflows/publish.yml`: `on: release: types: [published]` plus `workflow_dispatch`
   with a `dry_run` input (default `true`). `permissions: contents: read` (the job adds
   `id-token: write`, Decision 8). `concurrency: publish`, never cancelled.
2. The version, before any expensive step: read the tag from the release; strip one leading `v`;
   refuse a tag that is not a version; write it into `packages/moveby/package.json`. A dispatch holds
   no tag: the step is skipped, the package keeps `0.0.0-dev`, and the run stops at the dry run.
3. The gates (the Phase 1 list, in the same order; its one package build also serves the smoke and
   the publish below). Then a report step prints the ship core's `.wasm` size and the tarball's file
   count. Then `bun run packages/moveby/scripts/smoke.mts`. The smoke closes with
   `npm publish --dry-run`.
4. The publish step, release events only (`if: github.event_name == 'release'`): `npm publish` in
   `packages/moveby`, `--access public`, `--tag` derived from the version — a prerelease suffix →
   `ywc`, a full version → `latest` (Decision 9) — no token and no `--provenance` (Decision 8), the
   registry named. The step prints the version and the dist-tag before it runs.
5. **Test gate (objective):** a `workflow_dispatch` dry run on `main` is green end to end: guards,
   gates, ship build, smoke, dry-run publish. Its log prints the core `.wasm` size and the tarball's
   file count. The publish step is skipped, and the smoke's `npm publish --dry-run` is the last npm
   command. No version reaches the registry.
6. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must
   answer it correctly to reach `verified:2`.

### Phase 3 — the first real release

1. Tiger pushes, and publishes the release at https://github.com/intaniger/moveby/releases/new with
   the version as its tag (a leading `v` is optional). The tagged commit must already hold `publish.yml`: the run starts
   at the tag's ref, so the file lands on `main` before the first tag is cut.
2. The workflow runs the full path and publishes.
3. **Test gate (objective):** `npm view @i7r.tech/moveby@<version>` answers, and `npm dist-tag ls`
   shows the tag the version form picked (a `-ywc` version under `ywc`; a full version under
   `latest`). The release page links the green run.
4. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must
   answer it correctly to reach `verified:3`.

## Requirements

### Functional

- [ ] A push to `main` runs every gate of `CLAUDE.md` §10 on a clean checkout, with no gate command
      changed.
- [ ] The goldens run on the runner. They are not skipped.
- [ ] A published release runs the gates, the ship build, the smoke, and the publish, on the tagged
      commit.
- [ ] The publish step derives the dist-tag from the version form: a prerelease suffix → `ywc`, a
      full version → `latest`. The step prints both before it publishes.
- [ ] The published `package.json` holds the release's tag, with one leading `v` removed. A tag that
      is not a version refuses the run before any build.
- [ ] A dispatch dry run proves the whole path and publishes nothing.
- [ ] A re-run of a finished publish fails loudly (the version exists), and never overwrites.

### Non-functional

- [ ] Every tool version is named in the workflows: rustc `1.94.1` (default), `nightly-2025-10-27`
      (plus `rust-src`), wasm-pack `0.15.1`, bun `1.3.10`, Node 22.
- [ ] `permissions: contents: read` on `ci.yml`. `publish.yml` adds `id-token: write` on its one job.
      No npm token exists: no secret, no `NODE_AUTH_TOKEN`, no `_authToken` in the runner's npm
      config. A tripwire step proves it on every run, a dry run included.
- [ ] Each run's log prints its wall time (the macOS minutes are the cost driver).
- [ ] Only first-party `actions/*` are used, each pinned.

## Non-goals

- **A change to any gate command.** The workflow is a caller. `feedback_ci_non_interactive_not_yes`
  holds: every target is named.
- **The site.** `apps/site` keeps its own pin of `@i7r.tech/moveby` (decision 107: the docs trail by
  one release). The pin bump after a publish is a later row or Tiger's act.
- **Publishing `@i7r.tech/moveby-lang`.** That package has its own flow in `~/works/ride`.
- **Release notes or assets.** The release body is Tiger's prose. npm is the distribution; no tarball
  is attached to the release.
- **Coverage, benchmarks, or a matrix of runners.**
- **The site's tests and playground check in CI.** They stay local until a later row.
- **Provenance.** `npm publish --provenance` fails from a private source repository: npm generates
  no provenance for one, even under trusted publishing (npm docs, "Trusted publishing"). It also
  needs a `repository` field in `packages/moveby/package.json` (absent today). A later row can add
  it if the repository turns public.

## Open Questions

*None.* Tiger answered the one open question on 2026-12-07: the dist-tag rule (Decision 9, decision
117). The eight forks of the first draft were folded into the Decision at Tiger's word: "Less OQs
are preferred" (2026-12-07).

## Constraints

- **The gates are the contract.** The workflows call the commands of `CLAUDE.md` §10 as they are.
  `clippy`'s `-D warnings` is how the "no new warning" rule becomes an exit code; the rule itself is
  unchanged.
- **The goldens never bless on CI.** `GL_GOLDEN_BLESS` stays unset there. A digest change is a defect.
- **`test ✓` is never deferrable** (`CLAUDE.md` §4.3 R3).
- **The ship recipe is the engine's own script.** The publish path calls `build:core` through
  `scripts/build.ts` (decision 99). No parallel CI build exists.
- **The workflow never edits the repository's files.** A mismatch refuses; it never fixes.
- **No flag answers a prompt** (`feedback_ci_non_interactive_not_yes`). Every target is named: the
  package directory, the registry, the dist-tag.
- **No npm token exists** (Decision 8). `ci.yml` holds `permissions: contents: read` only;
  `publish.yml` adds `id-token: write` on its one job. Setup-node's `registry-url` stays out: it
  would write a placeholder `_authToken`.

## Sub-tasks

*Removed 2026-12-07: the sketch is superseded by the real files — `.github/workflows/ci.yml` and
`.github/workflows/publish.yml` are on `main`.*

## References

| Topic | File / URL |
|-------|-----------|
| The gate commands | `CLAUDE.md` §10, the test table |
| The goldens' platform | `packages/wasm-engine/tests/baseline_test.rs:39`; `CLAUDE.md` §10 |
| The publish that moves into CI | `.claude/tasks/lib-package.md` (Non-goals; decisions 91, 99) |
| The decision list (91's amendment is owed at fold time) | `~/works/interactive-resume/docs/engine-library/10-decisions.md` |
| The release event (activity types; drafts; prereleases; `GITHUB_REF`) | GitHub docs, "Events that trigger workflows", section `release` (read 2026-12-07) |
| The runner image (Chrome 158; Node 22; rustup; no wasm-pack) | `actions/runner-images`, `images/macos/macos-15-arm64-Readme.md`, image `20261130.0572.1` (read 2026-12-07) |
| The minute rates (`$0.062` macOS / `$0.006` Linux; private repositories draw from included compute) | GitHub docs, "Actions runner pricing" (read 2026-12-07) |
| The npm credential: trusted publishing (npm ≥ 11.5.1, Node ≥ 22.14.0, `id-token: write`, `repository.url` match, provenance skipped for private repositories, two-day validation window) | npm docs, "Trusted publishing" (read 2026-12-07; Tier 2) |
| The dist-tag | npm docs, "dist-tag" (Tier 2) |
| The registry state (five versions; `latest` = `0.21.3-ywc`) | `npm view @i7r.tech/moveby` (2026-12-07) |
| The smoke this row calls | `packages/moveby/scripts/smoke.mts` |
| The ship build this row calls | `packages/moveby/scripts/build.ts`; `packages/wasm-engine/package.json` (`build:core`) |
| The CI conduct rule | memory, `feedback_ci_non_interactive_not_yes.md` |
| The workflows | `.github/workflows/ci.yml`, `.github/workflows/publish.yml` |
| The runs | `47690052711` = Phase 1's green gate (810 / 77 / 315, wall 3m9s) · `47690496275` = Phase 2's green dry run (144 065 B, 26 members, publish skipped) · `47693657584` = Phase 3's green release run (`0.21.4-ywc` published under `ywc`, wall 3m35s) · `47692493509` = the dry run of the OIDC file `cd5f8c8` (tripwires ✓, 144 065 B, 26 members, publish skipped, wall 3m20s) · `47688908936` red (bun.sh DNS) · `47689319619` green, clock printed 0m0s |
| No `ENGINE_FOUNDATIONS.md` card | this row writes no engine code; it only calls the gates |
