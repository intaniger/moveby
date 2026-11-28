# Build / Compiler-Flag Review — diff plan

**Subject:** compiler & build-flag adjustments across `packages/wasm-engine/Cargo.toml`,
`apps/web/next.config.js`, `packages/engine-binding/`
**Date:** 2026-06-13 · **Reviewer:** Claude (independent review, no FSM) · **Branch:** `rfc-hills-settle`
**Toolchain measured:** rustc 1.94.0 · wasm-pack 0.15.0 · bundled wasm-opt = **binaryen v117** · `--target bundler`
**Status:** ✅ **APPLIED 2026-06-13** — strict-minimal variant (`codegen-units = 1` + the two `DO NOT`
guardrails) per Tiger. Verified: 52 tests green, release build OK (target_features intact), −365 raw / −178 gzip.

---

## TL;DR (verdict)

Every claim below is **measured** (20 controlled release builds, `Cargo.toml` restored after each), not estimated.

1. **The only safe, real lever is `codegen-units = 1`** in a new `[profile.release]`. Measured payoff
   (clean same-session baseline-vs-applied): **−365 raw / −178 gzip (≈ −1%)** on the shipping `.wasm` — the
   whole prize. (Absolute bytes drift ~1-2% build-to-build; the **delta** is the stable, reproducible quantity.)
2. **Two "size" flags are traps — do NOT apply them** (and the diff *documents* why, so they aren't re-tried):
   - `strip = true` → **breaks the build** (`wasm-opt: error validating input`). Mechanism below.
   - `opt-level = "s"/"z"` → **measured *larger*** (opt=z: **+1 632 raw / +811 gzip**), not smaller.
3. **`next.config.js`: no change.** `ignoreBuildErrors:true` is calibrated (paired with a separate
   `check-types` task); `--webpack` + `asyncWebAssembly` are required and correct for Next 16.
4. **`engine-binding/` (TS): no change.** It has no `tsconfig` by design (transpiled by Next); the
   inherited `@repo/typescript-config` chain is already `target:ES2022 / module:ESNext / strict` —
   optimal, and the hot file `webgl.ts` compiles to native ES2022 with zero downlevel.

**Honest framing:** the shipping wasm is *already* ~41 KB raw / ~17.9 KB gzip (wasm-pack's default
`wasm-opt -O` already runs). The achievable win is ~0.2 KB gzipped — below the threshold the project's
own [[feedback-quantify-before-microoptimizing]] rule treats as worth chasing. The durable value of this
review is the **two documented traps**, not the 210 bytes. Applying F1 is a judgement call (Tiger's).

---

## Context correction (load-bearing)

The artifact currently in `packages/wasm-engine/dist/wasm_engine_bg.wasm` is **260 558 bytes — a `--dev`
build**, not what ships. Proof: it is full of debug strings — absolute toolchain source paths
(`/Users/intaniger/.local/share/mise/.../core/src/...`), panic messages, `src/polyline.rs`, UB-check text
(80 debug-ish strings). It is produced by the `dev` watch script (`wasm-pack build --dev`, currently live
under `turbo dev`). The **release** build (`bun run build` → `wasm-pack build --release`) is **40 884 bytes**.
All numbers below are release builds. `dist/` is fully git-ignored (`*`), so none of this is committed.

---

## Measurement data (reproducible)

Isolation bisect — baseline = no `[profile.release]` (cargo defaults; wasm-opt `-O`):

| variant (one flag on baseline) | build | raw bytes | `target_features` present? |
|---|---|---|---|
| *(baseline)* | PASS | 40 884 | yes |
| `lto = "fat"` | PASS | 40 884 | yes |
| `codegen-units = 1` | PASS | **40 486** (−398) | yes |
| `panic = "abort"` | PASS | 40 884 | yes |
| **`strip = true`** | **FAIL** | — | **NO (`feats=[]`)** |
| `lto+cu1+panic` (no strip) | PASS | 40 486 | yes |
| full profile **+ wasm-opt disabled** | PASS | 42 580 | no — *rustc output is valid; only wasm-opt rejects it* |

Level sweep (no `strip` anywhere — all PASS) — **raw / gzip** bytes:

| config | raw | gzip |
|---|---|---|
| baseline (`wasm-opt -O`) | 40 884 | 17 954 |
| `wasm-opt -O3` | 40 868 | 17 953 |
| `wasm-opt -Os` | 40 884 | 17 954 |
| `wasm-opt -Oz` | 40 621 | 17 960 ⟵ raw↓ but gzip↑ |
| cargo `opt-level="s"` | 42 142 | 18 673 ⟵ **bigger** |
| cargo `opt-level="z"` | 42 516 | 18 765 ⟵ **bigger** |
| **opt3 + lto + cu1 + panic + wasm-opt -O3** | **40 475** | **17 744** ⟵ smallest |

Reading: wasm-opt level is **noise** (±0.3% raw, gzip flat). cargo `opt-level` *down* makes it **worse**.
The −210 gzip of the winning row is attributable to **`codegen-units=1`** (every other component measured ~0).

---

## F1 — `Cargo.toml`: add a minimal release profile  *(APPLIED — strict-minimal)*

**Why `codegen-units=1`:** it compiles the whole crate as a single unit, so the per-frame projection math
in `lib.rs` inlines freely across `camera.rs`/`track.rs`/`vec.rs`. Build-time-only cost; the one component
with a measured size win. Tiger chose the **strict-minimal** variant — `codegen-units = 1` plus the two
`DO NOT` guardrails, dropping the zero-benefit `lto`/`panic` lines. **No `[package.metadata.wasm-pack]`
block** — the wasm-opt level change buys ≤1 gzip byte. As applied to the tree:

```diff
--- a/packages/wasm-engine/Cargo.toml
+++ b/packages/wasm-engine/Cargo.toml
@@
 [lib]
 crate-type = ["cdylib", "rlib"]
+
+[profile.release]
+# codegen-units = 1 compiles the crate as one unit, so the per-frame projection math in lib.rs
+# inlines across camera/track/vec: measured ≈ −1% smaller release .wasm (~−360 raw / −180 gzip;
+# exact bytes drift a little build-to-build, the delta is stable). Build-time-only cost.
+# Full measurement table: .claude/reviews/build-flags-diff-plan-20260613.md
+codegen-units = 1
+# DO NOT `strip = true`: it drops the `target_features` custom section, after which wasm-pack's
+#   bundled wasm-opt (binaryen v117) aborts the build with "error validating input". If you ever
+#   need to strip, do it via wasm-opt (`--strip-debug`), never via cargo.
+# DO NOT lower opt-level to "s"/"z": measured LARGER here (opt=z: +1 632 raw) — less inlining
+#   defeats wasm-opt's later dead-code elimination. Keep the implicit default opt-level = 3.
```

**Tradeoff (CP1):** a slightly longer release compile (`codegen-units = 1` serializes codegen into one unit)
in exchange for ~0.2 KB gzip. Only the **release** build is affected; `cargo test` (dev profile) is untouched
— confirmed by the 52-test gate staying green after the change. `lto`/`panic` were dropped (each measured
~0 size effect); if max cross-crate inlining is ever wanted, `lto = "fat"` is the safe add — it preserves
`target_features` (unlike `strip`), at a measured ~0 size cost and a below-floor runtime upside.

---

## F2 — the two traps (negative findings, encoded as the comments above)

- **`strip = true` is a build-breaker here.** Root cause, fully traced: Rust 1.94 emits a `.wasm` advertising
  post-MVP features (`reference-types`, `multivalue`, `sign-ext`, `bulk-memory`) in a `target_features`
  custom section. wasm-pack's bundled wasm-opt is **binaryen v117**, which has those features *off by default*
  and **auto-enables them by reading that section**. `strip=true` deletes the section (bisect: `feats=[]`),
  so wasm-opt validates against MVP and aborts: `error validating input`. (`wasm-opt = false` proves rustc's
  own output is valid — only the optimizer rejects the stripped module.) Safe alternative if stripping is
  ever wanted: `wasm-opt = ["-O", "--strip-debug"]` (runs *after* the section is consumed).
- **`opt-level = "s"/"z"` is counterproductive here** — measured *larger* on both raw and gzip. Documented inline.

---

## Surface B — `apps/web/next.config.js`: no change

- `typescript.ignoreBuildErrors: true` — **deliberate, leave as-is.** Types are enforced by a separate
  `check-types` task (`next typegen && tsc --noEmit`, run under `turbo run check-types`). Flipping it would
  duplicate type-checking into every `next build` for no safety gain. Not a defect.
- `webpack(){ … asyncWebAssembly:true }` + the `--webpack` flags in `dev`/`build` are **required and correct**:
  Next 16 defaults to Turbopack, but the WASM async-loading experiment is webpack-specific, so the project
  pins webpack on purpose. Leave.
- No production compiler-flag win available that isn't already a Next 16 default (SWC minify, `reactStrictMode`).
  `compiler.removeConsole` would shave a few bytes from non-engine code but nothing on the render path
  (`webgl.ts` has no `console.*` in the hot loop) — not worth a config change.

## Surface C — `packages/engine-binding/` (TS): no change

- The package ships raw `.ts` via `exports` and is transpiled by Next under `apps/web` (`transpilePackages`),
  so it has **no `tsconfig` of its own by design** — its "compiler settings" *are* apps/web's.
- That inherited chain (`@repo/typescript-config/nextjs.json` → `base.json`) is already
  `target: ES2022`, `lib: es2022`, `module: ESNext`, `strict`, `isolatedModules`, `noUncheckedIndexedAccess`
  — optimal. The hot file `webgl.ts` (`class RoadRenderer`, arrow fns, template-literal GLSL) compiles to
  native ES2022: **zero downlevel/polyfill/regenerator overhead.** Nothing to tune.
- The GLSL strings are compiled at runtime by the browser GL driver — not a build-time flag we control.

---

## Out of scope (checked the boundary)

- **RUSTFLAGS `+simd128` / SIMD** — already adjudicated **DEFER** (`render-hotpath-simd` RFC: µs-magnitude;
  Safari ≥16.4 whole-module validation; and the hot math is migrating to GLSL via project-in-shader). Not revisited.
- **wasm-bindgen `--reference-types` / `--weak-refs`** — left off for the same Safari/compat caution that
  deferred SIMD; the module already uses reference-types internally without the bindgen flag.
- **Runtime frame-time delta of `cu1`/`lto`** — would need the profiler; prior profiling
  (`zero-copy-staged-profiles`) puts frame time below the perceptual floor (data-movement-bound), so no
  measurable win is expected. Not claimed.

---

## Applied & verified (2026-06-13)

Strict-minimal variant applied to `packages/wasm-engine/Cargo.toml`. Verification (clean, same-session):

1. **Test gate:** `cargo test` → **52 passed, 0 failed** across the integration crates (2+3+7+22+4+14, plus
   doc-tests) — green. The suite has grown past the "30/30" of earlier sessions. (`[profile.release]` cannot
   affect `cargo test`, which uses the dev profile; this also confirms the manifest still parses.)
2. **Release build:** back-to-back, throwaway out-dirs — baseline **40 161 raw / 17 717 gzip** → applied
   **39 796 raw / 17 539 gzip** = **−365 raw / −178 gzip (≈ −1%)**. Build **succeeded** (wasm-opt validated;
   `target_features` still advertises `multivalue, reference-types` — because we did **not** strip).
3. `dist/` was never touched (all measurement built into throwaway dirs; `dist/` stays git-ignored).

**Outstanding (manual):** load the page once to confirm the road still renders — the change is build-flags
only (no source/logic touched), so this is a formality, but it closes the loop.

**Note on absolutes:** the earlier controlled-session table reads baseline 40 884; this session reads 40 161.
wasm-bindgen/wasm-opt output drifts ~1-2% build-to-build — so the committed comment cites the **stable delta**
(~−1%), not a fragile absolute. Do **not** apply `strip`/`opt-level z` (the documented traps).

---

## Addendum — 2026-06-21: binaryen flag sweep on the post-serde binary (by BROTLI)

**Why revisit.** Two things changed since 2026-06-13: (1) the binary is now **~134 KB raw / ~44.6 KB
brotli** — **3× larger** (text-rendering + roadside-objects + scenery + field landed; serde *removed* by
`engineconfig-decoder`), so the old "win below the floor" verdict (set on a 40 KB binary) needed
re-checking; (2) the shipped artifact is **brotli**-precompressed (`apps/resume` precompress), but the
2026-06-13 sweep measured **gzip** — the wrong metric. Tiger asked to tune the binaryen (`wasm-opt`) flags.

**Method.** Built once with `wasm-opt = false` → fixed pre-opt input (161 298 raw / 49 109 br); ran the
bundled binaryen v117 manually with each flag set (deterministic ⇒ every byte below is reproducible, not
drift); measured `brotli -q 11`. rustc profile = `codegen-units = 1` throughout.

| `wasm-opt` flags (on the fixed input) | raw | **brotli** |
|---|---|---|
| *(none — pre-opt)* | 161 298 | 49 109 |
| `-O` (wasm-pack DEFAULT) | 134 395 | 44 565 |
| `-Os` | 134 395 | 44 565  ⟵ byte-identical to `-O` |
| **`-O2`** | 136 200 | **44 213**  ⟵ **−352 vs default; brotli best** |
| `-O3` | 134 558 | 45 023 |
| `-O4` | 135 276 | 45 398 |
| `-Oz` | 134 009 | 44 706  ⟵ raw best, brotli WORSE |
| `-O2 --converge --strip-debug --strip-producers` | 135 828 | 44 177 |
| `-O2 … --strip-target-features` | 135 719 | 44 038  ⟵ smallest, but TRAP (below) |

**Findings (corrects the 2026-06-13 "wasm-opt level = noise" line — that was gzip):**
1. **`-O2` beats the wasm-pack default `-O` by −352 B brotli (−0.8%)** — a real, deterministic lever the
   gzip sweep missed. Mechanism: the default `-O` is byte-identical to `-Os` here (shrinkLevel 1); `-O2`
   (shrinkLevel 0) emits a ~1.8 KB **larger raw** module that **brotli compresses better** (more uniform).
   Tradeoff: **+1.3 % raw for −0.8 % wire** — applied (brotli is what ships); revert to `-O` if raw/parse
   memory is the priority. **APPLIED:** `[package.metadata.wasm-pack.profile.release] wasm-opt = ['-O2']`.
2. **`-Oz`/`-Os` remain traps for the network metric** — smallest raw, *larger* brotli. (`-Oz` is the right
   call only if raw is the target.)
3. **`--converge` + strips** shave another ~36 B brotli but are inconsistent (`-O2 --converge` *alone* is
   worse) — not worth the build time / noise.
4. **`--strip-target-features`** is the new low (44 038) but **relocates the 2026-06-13 trap**: the output
   then fails wasm-opt re-validation (`bulk memory requires --enable-bulk-memory`). Safe to *ship* (browsers
   detect features from opcodes, ignore the section) but fragile (no re-optimization, relies on that) — for
   −0.3 % it is **declined**.
5. **LTO re-tested** (`lto = "fat"`, full rebuild + `-O2`): **44 297 br — +84 WORSE** than `codegen-units=1`
   alone, at ~7× the build time. Same null result as 2026-06-13; `codegen-units = 1` stays the only rustc lever.

**Net (this task):** the default-`-O` decoder build 44 604 → `-O2` **44 213 br = −391 B (−0.88 %)**. Small
(near the [[feedback-quantify-before-microoptimizing]] floor) but real, free, build-time-only, and the
metric (brotli) is now correct. `dist/` rebuilt locally (git-ignored); manifest parses (cargo test green).
