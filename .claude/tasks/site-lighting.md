# Task: site-lighting — the site teaches light

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_library-extraction.md (the board). -->

## Status — latest (2026-12-07)

**Build state:** Phases 1 and 2 are committed as `bba94cf` on branch `docs/site-lighting`, pushed, and open as PR #16. Rebased onto `10b7a05` (PR #14 merged) the same day: one conflict, the board's debt table; the quick-start page merged cleanly, and the asset-image Callout now names 0.21.5 as the installed version (the pin move made its "0.21.4-ywc" sentence stale; 0.21.5 ships no `setAssetImage` — probed on the npm tarball). Gates on the rebased tree: `build` 0, `check-types` 0, `bun test` 93 pass / 8 fail (the same 8).

**The pin moved (2026-12-07).** The site installs `@i7r.tech/moveby` at one exact version (decisions 107, 112). The pinned `0.21.4-ywc` had no lighting: its compiler refused `ambient_r` with `SCENE_NAME`. The first release of lighting, `0.21.5`, failed to publish at first, because its tag did not match `packages/moveby/package.json`. Tiger reported it published, and `npm view` shows `0.21.5` as `latest`. `apps/site/package.json` and `apps/site/bun.lock` name `0.21.5`, in the PR's one commit. The gates ran again on the published package (see "Gates").

**Gates.** Both phases passed their test gate alone (executive order, standing T5 deferral). D100 and D101 are booked on the board. The row stops at `implemented`.

| Check | Pinned package `0.21.4-ywc` (the base) | Package packed from `6cab09e` (the lit one) |
|---|---|---|
| `bun test` in `apps/site` | 89 pass, 7 fail | 93 pass, 8 fail (101 tests) |
| `bun run check-types` | 0 errors | 0 errors |
| `bun run build` | fails on `night-ride`: `An out field of the scene is not camera_x or camera_y. (ambient_r)` | exit 0 |
| `bun run check` (Chrome) | not run | all green: `playground: ok`, `lighting: ok`, `lighting page: ok`, `sample: lighting/night-ride/main.ts ok`, `no WebGL: ok` |

The 8 failures with the lit package are the 7 of the base and the size-fact test of the landing page (one kilobyte of gzip rounding). The plan does not own that test (see Non-goals).

**Measured by pixel** (`scripts/check.mts`, `checkLighting`). The number is the mean over the canvas of red + green + blue for one pixel, so it runs from 0 to 765. At 10 m: dark scene (dusk 1, lamps 0, beam 0, halo 0) 79.44; dusk 0 gives 443.03; lamps at 1 give 114.09; halo at 1 gives 81.17. At 125 m, with the beam on, over one turn of 16 reads: 79.66 at the dimmest read, and 108.63 to 113.10 at the brightest read in three runs. On the page `/lighting/` itself (`checkLightingPage`): 79.46 with the lamps off and 125.03 with the lamps on; `lighting()` is ticked at the first mount, and no refusal shows. The share card, `static/og/lighting.jpg`, is 55 757 B.

**Departures from the plan.**

1. The scene is larger than the first draft. The camera is very wide (`CAMERA_DEPTH` about 0.268), and the first lamps added 0.23 to the canvas mean: too little to see. The camera is now 5 m high, the lamps stand 50 m apart from z = 30 to z = 380, and the searchlight stands nearer with a lower pitch.
2. The page changes five files that the plan did not name. All five are in `apps/site`, so the write-set holds. `src/lib/lighting.ts` (new) holds the windows of the scene file and the numbers of the worked example. `src/routes/vite/+page.svelte` names light in its two `LAYER_*` bullets. `src/routes/benchmark/+page.svelte` and `src/lib/meta.ts` say "six of the playground scenes": the benchmark measured six, and there are seven now. `scripts/og.mts` names the lighting card in a comment.
3. The Chrome check gained a step that the plan did not list: `checkLightingPage` loads `/lighting/` and reads its own canvas. The Playground checks drive `night-ride` through the picker of `/playground/`, and a first mount takes its layers from another path. That step has no mutation test: it was not made to fail on purpose.
4. The plan said "one Chrome check at the end". The check ran more than once. It was flaky at a machine load of about 7 (another session was building): `smallest-road/driving.ts` read 100 percent black once, and the home hero "did not move" once. Both runs were green on a rerun.

**Re-run on the published `0.21.5`** (after the pin moved). `bun install` in `apps/site` changed only the `@i7r.tech/moveby` lines of `bun.lock`. The npm copy equals the packed copy of the first runs, except for its `package.json` and one file, `bin/tooling/wasm_engine_bg.wasm`. Results: `bun run build` exit 0; `bun test` 93 pass and 8 fail, the same 8 as above (the 7 of the base and the size-fact test); `bun run check-types` 0 errors; `bun run check` green, with `lighting: ok` and `lighting page: ok` (79.46 with the lamps off, 125.05 with them on). The size-fact test still fails by one kilobyte of gzip rounding: it needs its own look, and this plan does not own it.

---

## Summary

The site shows every layer of the library except one. The light-sources plan (row 23, `implemented`) added `lighting()`, but the site does not teach it. This plan adds one page, `/lighting/`, under "Learn moveby". The page explains light from the pixel up. It walks through one complete scene. It draws that scene live, with controls for the lights. The cost: the site cannot build until the pin moves to a version with lighting.

---

## Context

The site has a Playground. The Playground draws a prebuilt track with a list of layers. The reader changes the inputs of the scene and the layer list. Every variant comes from a folder under `apps/site/samples/` that holds a `variant.json`.

```
 samples/<id>/scene.moveby ──moveby build──► track.bin + scene.wasm ──► static/tracks/<id>/
                                                                             │ fetch
 Playground.svelte:  loadTrack ─► createScene(canvas, track, [layers…]) ─► scene.draw(inputs)
```

The Playground knows six layers: `backdrop road field sky scenery text`. It does not know `lighting()`. A track that writes a light value needs `lighting()` in the list (`LAYER_UNLISTED`). A track that writes none refuses it (`LAYER_MISSING`). So the Playground cannot draw a lit track today, and it must not list `lighting()` for a track that has no light.

The pages say light does not exist. Quick Start (`src/routes/quick-start/+page.svelte:293`, `:319`) says an `out field` is `camera_x` or `camera_y`. The language page and `samples/failing/other-out-field/expected.txt` repeat that rule. The library now also reads `ambient_*` and `sky_*`.

The model of light is in `.claude/ENGINE_FOUNDATIONS.md` §17 and in `packages/engine-binding/src/shaders/light.glsl`. Its reader-facing form is the "Light" section of `packages/moveby/README.md`.

---

## Decision

Add the page `/lighting/` and a lit variant, `night-ride`. The Playground lists `lighting()` for a variant whose manifest says `"lighting": true`, and for no other. The page shows `night-ride` in a live Playground and explains it in steps. Each step is a window of the one scene file. The page also adds `lighting` to the API page, and corrects the `out field` sentences. The plan writes only the `site` surface.

---

## Architecture / Design

**The place of the content**

| Option | Verdict | Why |
|---|---|---|
| A new page `/lighting/` with a lit Playground variant | **chosen** | A canvas with four controls and a long explanation needs a page of its own. The Playground, its test and its Chrome check already handle a variant. The layer checkbox teaches `LAYER_UNLISTED` with no new code. |
| A section of the Quick Start | lost | The page has 668 lines. Its job is the first program. Light is an optional seventh layer. The Quick Start gets one table row and one link instead. |
| Prose only, as PR #14 did for `setAssetImage` | lost | The order asks for a live canvas. |
| A bespoke canvas component | lost | It copies the loader of `Playground.svelte`, and the check and the tests do not see it. |

**The steps of the page.** Each step shows a window of `samples/lighting/night-ride/scene.moveby` (the `lines` prop of `Sample`). One file is one home for the scene. Cost: a window can drift when the file changes. A test pins the first line of each window.

**The Playground change.** `variants.ts` gets `lighting?: boolean` on a variant and `lighting` last in `LAYERS`. The Playground lists the layers that the variant can use: the six, and `lighting` when the flag is set. A compact playground keeps its `layers` prop. The test `a variant lists lighting() exactly when its scene writes a light value` keeps the flag honest.

---

## Implementation Plan

### Phase 1 — a lit track that the Playground draws

1. Add `samples/lighting/night-ride/`: `scene.moveby`, `road.json`, `atlas.json`, `kenpixel_square_fnt.json`, `variant.json`. The scene has a dusk input, eight street lamps, a sweeping beam, halos and one sign.
2. Add `lighting` to `variants.ts` and to `Playground.svelte`, per the Decision.
3. Add the two tests of the Playground and the lighting check of `scripts/check.mts`.
4. **Test gate (objective):** in `apps/site`, `bun test tests/playground.test.mts` passes, including `a variant lists lighting() exactly when its scene writes a light value`. `bun run check-types` reports 0 errors. The base is 89 pass and 7 fail with the pin, and 86 pass and 10 fail with the lit package (three more fail because the pages are not changed yet).
5. **Comprehension gate (subjective):** the question is booked as D100.

### Phase 2 — the page

1. Add `src/routes/lighting/+page.svelte`, the nav entry, the `META` entry and the share card.
2. Add the `lighting` entry to `src/lib/api.ts`, the layer row and the link to the Quick Start, and correct the `out field` sentences in the Quick Start and the language page. Update `expected.txt` of the failing sample.
3. Add `tests/lighting.test.mts`.
4. **Test gate (objective):** in `apps/site`, `bun run build` then `bun test` has no failure beyond the 7 of the base and the one size-rounding test (see Constraints). `bun test tests/lighting.test.mts` passes. `bun run check-types` reports 0 errors. `bun run check` (the Chrome check, once) prints `playground: ok` and `lighting: ok`.
5. **Comprehension gate (subjective):** the question is booked as D101.

---

## Requirements

### Functional

- [x] `/lighting/` is in the nav under "Learn moveby", and the Quick Start layer table has a `lighting()` row that links to it.
- [x] The page draws `night-ride` live, with the layer list that has `lighting()`. The dusk input changes the picture. The lamp input changes the picture. Both are measured by pixel.
- [x] A reader who unticks `lighting()` sees `LAYER_UNLISTED` from the library.
- [x] The Playground lists `lighting()` for `night-ride` and for no other variant.
- [x] Every code block on the page is a file that the site builds. The `.ts` file type-checks.
- [x] The page covers the six points of `ENGINE_FOUNDATIONS.md` §17's hook: the stage (per pixel), the space, the falloff, the surface angle (none), the limit on lights, and the unlit scene (unchanged).
- [x] The API page has an entry for `lighting`.
- [x] No page says that `camera_x` and `camera_y` are the only out fields.

### Non-functional

- [x] The prose of the page meets ASD-STE100, except the published copy of the `META` entry.
- [x] The plan writes only `apps/site/**` and the plan documents.
- [x] The pin and `bun.lock` move together, and only to a version with lighting: `0.21.5`.

---

## Non-goals

- A change to the library, the engine or the package. The page teaches what shipped in row 23.
- Road words on a light (`s`, `lateral`, `heading`) and a headlight that follows the camera. Row `light-road-frame` owns them. The page does not show them.
- A light editor. The Playground changes numbers that the scene reads. It does not edit the scene.
- The `landing` size fact. A test for it (`the size fact equals the minified, gzipped size of the installed package`) fails by one kilobyte of rounding with the lit package. It belongs to the pin move, not to this plan.
- Publishing a version. That is Tiger's act.

---

## Open Questions

*None.*

---

## Constraints

- **The pin.** `apps/site/package.json` pins `@i7r.tech/moveby` at one exact version (decisions 107, 112): `0.21.5`, the first version with lighting. `0.21.4-ywc` has no lighting, so a tree with this plan and that pin cannot build. The pin, `bun.lock`, the samples, the page and the tests go in one commit (the site-radians row holds the precedent). The gates of the first runs used a package packed from `6cab09e`, with the pinned package saved and restored by content hash. They ran again on the published `0.21.5`.
- **Every sample is a file** (`src/lib/samples.ts`). No code is pasted into a page.
- **A manifest agrees with its scene** (`tests/playground.test.mts`): the inputs and the assets.
- **The Chrome check** (`scripts/check.mts`, `checkVariant`) removes `scenery()` from every variant and expects `LAYER_UNLISTED`. So `night-ride` has image objects. It also turns the sky off and expects no refusal.
- **A lamp lights the ground only through `field()`** (README, "Light"). So `night-ride` has `fields` in its road.
- **One Chrome check at the end**, not one per phase (`feedback_site_chrome_check_once_at_end`).
- **The pages follow the library.** A sentence that the library made false is wrong now, so Phase 2 corrects it.

---

## References

| Topic | File / URL |
|-------|-----------|
| The model of light (Tier 3; Real-Time Rendering 4e Eq. 5.16 p. 114 and Eq. 5.18 p. 115 are its Tier 1 sources) | `.claude/ENGINE_FOUNDATIONS.md` §17; `packages/engine-binding/src/shaders/light.glsl` |
| The properties, the limits and the rules, for a reader | `packages/moveby/README.md`, "Light" |
| The design and its worked numbers | `.claude/tasks/light-sources.md`, "The light at one pixel" |
| The site-radians precedent: hold the work for the pin | `.claude/tasks/_library-extraction.md`, row `site-radians` |
| The asset-image docs that waited for the pin (prose only) | PR #14, `docs/site-asset-image` |
| The release that failed at first, then published | the first run of `0.21.5` in `.github/workflows/publish.yml` (tag `0.21.5`, `package.json` `0.21.4-ywc`); `npm view @i7r.tech/moveby dist-tags` shows `latest` = `0.21.5` |
