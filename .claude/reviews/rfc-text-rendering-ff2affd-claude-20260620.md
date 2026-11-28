# Track-C — rfc-text-rendering@ff2affd (2026-06-20)

**Status:** track-C complete · held at `(C, ¬T)` — Tiger authors track-T independently; NO reconcile/adjudicate/settle yet.
**Verdict: SHIP WITH FIXES** — 0 BLOCKING, 8 ADVISORY.

## Scope & method

Two-track-C producer run over the full `ff2affd` changeset (`feat: text-rendering ST0–ST6`):
- **Rust core** — the named `code-review` workflow (`wf_49c9c896-326`, 15 agents): one reviewer per file over the 8 wasm-engine `.rs` files + the §8 `cargo test`-seam agent → adversarial PDF re-read of every BLOCKING/borderline → synthesis. 2 candidates dropped on re-read.
- **TS/GLSL** — one adversarial reviewer (`a7c60dfda…`) over `passes/text.ts`, `shaders/text.{vert,frag}.glsl`, `passes/index.ts`, `webgl.ts`, `app/page.tsx`, the GL-spy test.

Calibrated per CODE_REVIEW.md Part 0 (book = severity; CLAUDE.md/DO_AND_DONTS = idiom baseline; AUTHOR_PROFILE not imported). Settled idioms NOT re-litigated: off-by-default `max_*_draw_bytes()>0` gating, the zero-copy `fill_*_and_view`+`bufferSubData` seam, the twin shaders, the `tests/` GL-spy strategy, per-label `u_color` draws.

**Clean on every riskiest dimension** the brief named: the camera-anchor pre-scale `(x·z/CD, y·z/CD, z)`→NDC`(x,y)` projection, the road `R=N(s)` no-flip frame, the fall `y(Δs)` lerp, the worst-case sizing `Σ quads·6·5` + the never-realloc view contract, the validation/error model (T1–T8), determinism (binary-searched glyphs, no HashMap iteration), the `TextPass` GL state restore (the load-bearing `depthMask(true)`), the per-label loop bound, the `gl.ALPHA` mipmap loader, the branchless fragment, and the page's async lifecycle (no double-free / use-after-free — traced).

## Findings (all ADVISORY) — with provenance

| # | Location | Principle | Provenance | Note |
|---|---|---|---|---|
| 1 | `shaders/text.vert.glsl:23-24` | §18/§21 comment lies | **CHANGESET (mine, Final-phase)** | The comment claims "MUST match the Rust depth_ndc" + "never coplanar… can't z-fight". Both false: depthNdc runs **mediump** in text.vert vs **highp** road/scenery + **f32** Rust, AND depth is `f(scale)=f(CAMERA_DEPTH/cz)` — **elevation-independent** — so a LOW road label (`s=800`, `elevationM 0.2`) IS near-coplanar in depth with the road. On worst-case **fp16** mediump the ≤0.0019-NDC quantization could let the road occlude the glyph's bottom sliver (≤~0.4px). Sub-pixel, fp16-only ⇒ ADVISORY. **Fix = correct the comment** to the true bounded guarantee; whether to raise that label's `elevationM` is a Tiger judgment call (a camera-ward depth bias would break group-0's intended hill/scenery occlusion — not that). |
| 2 | `tests/text_test.rs:561` (+635,660,686) | §20 DRY / name the combination | **CHANGESET (mine)** | The single-camera-label fixture `TextConfig{font:mock_font(),labels:vec![camera_label(…)]}` is re-spelled 4×, yet the file already has the parallel road helper `one_road_label` (3 uses). Asymmetry is the tell. Fix = add `one_camera_label` (the twin partner — DRYs scaffolding, freezes nothing). |
| 3 | `tests/text_test.rs:89` (+8 sites) | §18 searchable names | **CHANGESET (mine)** | `base=12.0` / `line_height=17.0` re-spelled as bare literals at the `layout(…)` sites + the `1/lineHeight` divisors; the file already names the third metric (`SCALE`). Fix = `const BASE`/`LINE_HEIGHT`. |
| 4 | `test_ext.rs:51,63,94` | §18 searchable names | **MIXED — my `:94` tipped it 2→3 sites** | MOCK demo velocity `8.0` repeated; my `demo_with_text` (L94) was the third site (the 2→3 that "DRY worth scales with site count" tips). Fix = `const MOCK_VELOCITY` in consts.rs. |
| 5 | `engine.rs:307` | §20 DRY (reuse selector) | **CO-RESIDENT (pre-existing `visible_window`)** | re-spells the `track_length()` body. Not my code (road/field windowing). Owning context = road/field; fix-as-freebie = `self.track_length()`. |
| 6 | `consts.rs:30` | §21 comment lies (stale pointer) | **CO-RESIDENT (commit 8322874)** | DASH-sync comment points at `webgl.ts`; DASH moved to `road.frag.glsl`. Pre-existing (my consts.rs change only added `TEXT_FLOATS_PER_VERTEX`). |
| 7 | `consts.rs:80,92` | §21 comment lies (stale pointer) | **CO-RESIDENT (commit 8322874)** | `depthNdc (webgl.ts)` pointer; moved to the per-pass `*.vert.glsl`. Pre-existing. |
| 8 | `engine.rs:457` | §21 comment lies | **TIGER — UNCOMMITTED tuning** | The working tree has your `30.0→20.0` velocity tuning, but the comment still says "30 m/s here". **Not in ff2affd** (which committed 30.0, matching). Update the comment when you commit the velocity change. |

**Disposition map (for the eventual settle — NOT applied):** mine = {1,2,3,4} → fix at settle; co-resident = {5,6,7} → tag to owning context (road/field; the 8322874 GLSL extraction), fix only if Tiger opts in; Tiger's = {8} → yours.

## Fidelity ledger
- text.vert.glsl:1 — FROM CODE, reproduced numerically (fp16 depthNdc quantization ≤0.0019 NDC; label-base separation ≤0.38px @ cz≈42m); CHANGESET via `git log --diff-filter=A`.
- engine.rs:307 — FROM TEXT (Clean Code Ch.6 Law of Demeter pp.93-99 + Ch.3 DRY p.48); refined §10/BLOCKING → §20/ADVISORY (a method reading its own field is permitted).
- test_ext.rs / text_test.rs:561 — FROM TEXT (Clean Code Ch.2 Searchable Names p.22 / Ch.17 G25 pp.300-301; SICP §1.3 p.67).
- engine.rs:457, consts.rs:30/:80, text_test.rs:89 — FROM CACHE (PRINCIPLES.md §18/§21; Clean Code Ch.4 p.63).
- 2 DROPPED: geometry.rs floor_to_multiple DRY (settled 2-site non-finding); camera.rs projects! §15 export (consumer-side principle; diff breaks the build).

## Held at (C, ¬T)
No diff-plan, no apply. The settle (mine = {1,2,3,4}) waits on Tiger's independent track-T + reconcile + adjudication (no-premature-settle).
