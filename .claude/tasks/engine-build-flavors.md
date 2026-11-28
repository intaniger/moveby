# Task: Engine build flavors — a lean production artifact (authoring surface gated to studio/staging)

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_index.md (the board). Add a row there for this RFC. -->

## Summary

> The shipped `.wasm` is one artifact serving two very different consumers: **`apps/studio`** (the
> authoring workbench — builds a live JS-object config every keystroke, encodes `.bin` exports) and
> the future **`apps/resume`** (production — will only ever *load* a prebuilt X2 `.bin` via
> `Engine::from_config_bytes` and render/ride). Today production would carry the **whole authoring
> surface it can never call**: the JS-object decoder (`decode.rs`, 676 lines of js-sys `Reflect`),
> the expression-string parser (`expr.rs` tokenize/parse — reachable *only* from `decode.rs`), and
> the X2 **encoder** half (`config_wire::encode` + `encode_config_bytes` — measured **+16,608 raw /
> +3,419 br** marginal). This RFC splits the build into **two flavors of the one crate** via a
> default-on cargo feature `studio` (OQ4, Tiger): `dist/` (full — studio/staging, byte-identical to
> today) and `dist-core/` (lean — `--no-default-features`, the `apps/resume` artifact, exposed as
> `@repo/wasm-engine/core` — OQ3, Tiger). Only **three `#[cfg]`
> sites** are needed — the two studio-only `#[wasm_bindgen]` roots (`Engine::new`,
> `encode_config_bytes`) plus `mod decode` — everything else (expr parser, encode half, varint
> writers) falls out by **DCE**, the proven `test_ext.rs` mechanism. Estimated lean saving **≈ −9 to
> −12 KB brotli of the 71.0 KB ship build (−13–17%)** + ~−30 KB raw (parse/instantiate) — estimate,
> **measured in P2** on the real nightly ship build. **Accepted tradeoffs:** (1) two artifacts to
> build/version (one crate, no code duplication); (2) the lean flavor is **bytes-only construction**
> — and X2 v1 **cannot yet carry `fields`/`text`** (`W4`/`W5`), so a full production scene is gated
> on X2 coverage follow-ups (**OQ1 → resolved (a), Tiger 2026-07-05**: ship this packaging RFC now;
> **`config-wire-fields` (v1.1) + `engine-text-wire` (v2)** are authored + boarded as the follow-ups
> that must land before `scroll-ride` P3 cuts production over to `.bin`). No physical code moves to
> `apps/studio` — analyzed and dominated (§ Fork 2).

---

## Context

**The two consumers, verified against current code:**

```
                    packages/wasm-engine (ONE crate, ONE .wasm today)
                    ┌──────────────────────────────────────────────────────────┐
   apps/studio ────►│ AUTHORING surface            │ RENDER + RIDE surface     │◄──── apps/resume
   (workbench,      │  new Engine(JsValue)         │  from_config_bytes(&[u8]) │      (production;
    every keystroke)│   └─ decode.rs (js-sys       │   └─ config_wire::decode  │       UNWIRED today —
                    │      Reflect walk, 676 ln)   │  update / seek / set_*    │       zero engine refs
                    │   └─ expr::parse (string →   │  fill_*_and_view ×4       │       in apps/resume/src;
                    │      postfix, ~340 ln —      │  *_draw_ranges ×3         │       scroll-ride P3 is
                    │      ONLY caller decode.rs)  │  depth_bounds/horizon/max │       the port RFC)
                    │  encode_config_bytes(JsValue)│  track_length/position/…  │
                    │   └─ config_wire::encode     │                           │
                    │  Side / DividerPattern (JS   │  shared core: from_parts, │
                    │   enum mirrors, adapter.ts)  │  track/camera/geometry,   │
                    │  lerp (VESTIGIAL: no JS      │  polyline+varint decode,  │
                    │   consumer anywhere)         │  expr::validate+eval      │
                    └──────────────────────────────┴───────────────────────────┘
                       studio-only: prod pays for it        both consumers
                       but can never call it
```

- **Both constructors converge on `from_parts`** — only field *extraction* differs
  (`engine.rs:324-334` JS-object vs `engine.rs:345-355` bytes). Everything downstream (O-table
  validation, sizing, build) is shared verbatim. Gating `new` removes *extraction only*.
- **`decode.rs` is private and single-purpose** (`lib.rs:50` `mod decode`): it exists to serve
  `Engine::new` and `encode_config_bytes` (`config_wire.rs:152` — decodes the live JS object before
  encoding). No other reacher.
- **`expr::parse` (tokenize → recursive descent → postfix) has exactly one caller:
  `decode.rs:467`.** The bytes path carries *compiled opcodes* and re-validates with
  `expr::validate_program` (W6) — the parser never runs in production. It is `pub` (native tests
  drive it) but `pub` does not root wasm code: only `#[wasm_bindgen]` exports do.
  **`expr.rs` itself is never `#[cfg]`-gated** — only its parser half (`parse`/`tokenize`/
  `strip_y_prefix`/`Parser`/`Token`/`FnKind`/`stack_depth`) is reachable solely from `decode.rs`
  and DCEs away with it. The evaluator half stays load-bearing in **both** flavors: `eval_expr`
  (`engine.rs:1315`, the per-frame shape-resolve — scenery-shape-equation's render path),
  `span_over`/`finite_over` (`engine.rs:775` + `contract.rs:1020`, the O10 domain check + cull
  widening inside the shared `from_parts`), and `validate_program` (`config_wire.rs:825`, the
  wire's own re-proof of a compiled program, W6) — `shape` was already covered by X2 v1 (unlike
  `fields`/`text`), so a shaped object already constructs and animates via `from_config_bytes`
  today, and the lean flavor must keep doing so unchanged.
- **The DCE precedent is already in-tree and measured**: `test_ext.rs` is `pub` for the `tests/`
  crates yet "unreachable from the `#[wasm_bindgen]` roots, so it is [stripped]" (`test_ext.rs:95`);
  and engine-config-wire P2 recorded that "`config_wire` dead-code-eliminates until a
  `#[wasm_bindgen]` export reaches it" (engine-config-wire.md § P2 — the P1→P2 delta was *purely*
  the export). Tiger's "`#[test]`-like inclusion" intuition maps onto exactly two mechanisms:
  **(a) DCE** for anything not rooted by an export (free, already proven), **(b) a cargo feature**
  for the things that *are* exports in one flavor — the only new machinery this RFC adds.
- **What production actually needs** (union of `packages/engine-binding/src` — the shared renderer —
  and the ride model): `update`, `set_aspect`, the 4 `fill_*_and_view`, the 3 `*_draw_ranges`,
  `depth_bounds`, `horizon_ndc_y`, the 4 `max_*_draw_bytes` (all engine-binding); `seek`,
  `track_length`, `position`, `set_paused`, `set_velocity`, `time` (the ride — Preview's ride mode
  drives production's exact pattern: `set_velocity(0)` + seek-owned position, `Preview.tsx:195-217`);
  `from_config_bytes` (construction). **Everything else is studio-only.**
- **`lerp` (`geometry.rs:258`)** is `#[wasm_bindgen]` with **zero JS consumers** (grep: no hits in
  studio, engine-binding, resume) — its own doc comment defers dropping to "a separate footprint
  call"; this RFC is that call. The *fn* stays (track/contract/engine call it as plain Rust); only
  the vestigial **export attribute** goes.

**Why this is insufficient today — the measured weight of the authoring surface** (all figures from
the cited research, ship build = nightly `-Cpanic=immediate-abort`, brotli = the shipped metric):

| component | raw | brotli | source |
|---|---|---|---|
| ship build, both codecs live (baseline) | 191,875 | 70,999 | engine-config-wire.md § P2 re-measure (2026-07-05) |
| `config_wire::encode` + `encode_config_bytes` (marginal) | +16,608 | +3,419 | same — measured post-P3 |
| `decode.rs` JS-object decoder | — | ≥ ~4,900 | engineconfig-decoder-sizing-20260621.md §A ("decoder adds 4.9 KB" over the 39.7 KB floor) — a **2026-06-21 lower bound**: decode.rs has since grown keyframes, shape, atlas-cells, laneSpans ⇒ today's cost is **higher, unmeasured** |
| `expr::parse` half of expr.rs | — | unmeasured | landed 2026-07-04 (shape-equation), never measured separately; DCE bonus riding on decode.rs |

`apps/resume` would download all of the studio column, forever, on every cold visit — the exact
"Core Principle 1 cost B trades away" the config-wire RFC flagged as accepted-for-studio; this RFC
un-accepts it **for production only**, where it buys nothing.

---

## Decision

Add a **default-on cargo feature `studio`** (name per OQ4, Tiger 2026-07-05) to `wasm-engine`
gating exactly the studio-only `#[wasm_bindgen]` roots — `Engine::new(JsValue)` (+ its private
`mod decode`) and `encode_config_bytes` — and drop `lerp`'s vestigial export attribute. Build **two
flavors of the one crate**: `dist/` (default features — studio/staging, `.d.ts` identical to today
minus `lerp`) and `dist-core/` (`--no-default-features` — the lean `apps/resume` artifact,
bytes-only construction), exposed as `@repo/wasm-engine` and `@repo/wasm-engine/core` (subpath per
OQ3, Tiger 2026-07-05) via a package `exports` map. Everything
not rooted by a remaining export (expr parser, encode half, varint writers) is stripped by **DCE**,
verified with twiggy and measured raw+brotli in P2. **No code physically moves to `apps/studio`**,
and no second crate is created — both analyzed and dominated (§ Fork 2). X2 coverage of
`fields`/`text` is **out of scope** (OQ1 names the follow-ups).

---

## Architecture / Design

### Expected Impact — ✅ MEASURED at P2 (2026-07-05, nightly `-Cpanic=immediate-abort` ship build; brotli = the shipped metric)

| flavor | raw | brotli | vs full |
|---|---|---|---|
| FULL (`dist/`, default `studio`) | 191,845 | 70,955 | — |
| **LEAN (`dist-core/`, `--no-default-features`)** | **126,656** | **43,258** | **−65,189 raw (−34.0 %) · −27,697 br (−39.0 %)** |

**The lean saving is ~2.5× the pre-build estimate** (−13–17 % br predicted → **−39 % br measured**).
The estimate summed only the *Rust* code of the authoring surface (encode −3,419 br + decode.rs
≥−4,900 br + expr parser ~−1–2 KB ≈ −9–12 KB br). It missed the dominant term: dropping
`Engine::new(JsValue)` + `encode_config_bytes(JsValue)` also strips the entire **js-sys `Reflect` /
`Object` binding interface** wasm-bindgen generates to read an arbitrary JS object — the import
section falls **16 → 4** functions (`__wbg_get`/Reflect.get, `isArray`, `number_get`, `is_object`,
`string_get` all gone). That glue + the Rust it wires up is the bulk of the −27.7 KB br. The bytes
path (`from_config_bytes` → `Uint8Array`) needs only trivial js-sys, so it keeps just 4 imports.

- **Full flavor:** `.d.ts` = pre-RFC minus exactly `lerp` (proven at source: `git diff src/geometry.rs`
  removes lerp's `#[wasm_bindgen]`; the regenerated `.d.ts` no longer exports it). `dist/` is a
  gitignored build artifact (no committed baseline to byte-diff — the source diff is the SoT).
- **Absence proof (two independent, ship-build-valid):** (1) import-section 16 → 4 (the decode glue
  above); (2) a names-retained dev-build twiggy set-diff — **125 `wasm_engine::` functions DCE'd from
  lean**: `decode` 46 · `contract` 32 (per-type `::decode` methods) · `config_wire` 26 (the *encode*
  half + writers) · `expr` 17 (the *parser* half) · `varint` 3 (writers) · `engine` 2 (`Engine::new`)
  — with a **guard confirming ZERO render-path symbols leaked** (`config_wire::decode`/`Reader`,
  `eval_expr`, `validate_program`, `span_over`, `from_config_bytes`, `polyline::decode`, `from_parts`
  all intact in lean).
- **Falsifiable abort (<5 KB br):** ✅ **CLEARED** — the −27.7 KB br saving clears the bar by 5.5×.

### Fork 1 — what "staging vs prod" maps onto (the mechanism)

| | **(a) cargo feature, default-on — CHOSEN** | (b) DCE only, no feature | (c) `#[cfg(test)]`-style |
|---|---|---|---|
| gates exports? | yes — `#[cfg(feature)]` removes the wasm_bindgen root | **no** — an export IS a root; DCE can never strip it | no — `cfg(test)` never applies to a cdylib build |
| test impact | none: default-on ⇒ `cargo test`/`wasm-pack test` see everything | none | breaks: the decoder isn't test code |
| verdict | the only mechanism that removes an *exported* fn from one flavor | correct for non-exports (and used: expr::parse, encode) | wrong tool — Tiger's "`#[test]`-like" intent is realized by (a)+(b) |

The gate set is deliberately **minimal — three `#[cfg(feature = "studio")]` sites**:
`lib.rs:50` `mod decode`, `engine.rs:323` `Engine::new`, `config_wire.rs:151` `encode_config_bytes`
(plus the `lib.rs:76-78` re-export line split). `config_wire::encode`, the `write_*` helpers,
`varint`'s writers, and `expr::parse` stay **unconditional Rust** — compiled for every `cargo test`
run, DCE'd from the lean `.wasm` because no root reaches them. This keeps the pure codec
round-trip-tested under *every* feature set, exactly the §1 test-behind-a-seam layout the config-wire
RFC built.

### Fork 2 — feature-gated flavors vs physically moving code to `apps/studio`

Tiger's ask named "remove / move some code to `apps/studio`". The physical-move option was analyzed
and is **dominated**:

| | **(A) one crate, two flavors — CHOSEN** | (B) split crate (`wasm-engine-authoring` cdylib under apps/studio) |
|---|---|---|
| `Engine::new(JsValue)` | stays, gated | **cannot move** — a constructor must live in the module that owns `Engine`; a satellite module can't hand an `Engine` instance across a wasm-module boundary |
| workaround for B | — | studio encodes JS→X2 bytes in the satellite, constructs via `from_config_bytes` on the lean engine — but X2 is **lossy** (quantized) and **refuses `fields`/`text`** ⇒ the live preview degrades; not viable today |
| encode half | stays, DCE'd from lean | could move — but then studio loads **two** wasm modules (fetch+instantiate ×2) to save production nothing extra |
| code health | zero relocation; whole impl stays in one file (`feedback_whole_impl_one_file`) | cross-crate `pub` sprawl for `EngineConfig` + sub-structs |
| verdict | same production exclusion, none of the costs | buys nothing A doesn't; costs studio a second module |

So "move to studio" is realized **logically, not physically**: the authoring surface leaves the
*production artifact*; the source stays where it is.

### What is deliberately NOT gated (measure before micro-optimizing)

`Side`/`DividerPattern` (JS enum mirrors — written only by studio's `adapter.ts`, but the `TryFrom`
impls serve both decoders; the JS glue is ~tens of bytes), the transport setters/queries
(`set_velocity`/`set_paused`/`velocity`/`time`/`position` — the ride uses most of them;
`Preview.tsx:195-217` is production's exact drive pattern), and the `fields` member of the JS-object
decoder. Each is unmeasured and individually tiny (`feedback_quantify_before_microoptimizing`); P2's
twiggy table records the numbers; **OQ2 → resolved NO** (Tiger, 2026-07-05) — none of these get
gated, this RFC or later.

### The seam discipline is untouched

Both flavors keep fail-loud construction (Foundations §6's `from_polyline -> Result` example; the
`W*`/`SCENERY_*` stable codes cross the seam unchanged), determinism (§11/CP13 — the feature changes
*which* extraction paths exist, never any math), and the per-frame zero-copy seam (no renderer, GLSL,
or `engine-binding` change: the lean flavor's surface is a strict subset, so `engine-binding`
compiles against either). Measurement method per Foundations §14 (measure the real pipeline, report
the shipped metric — brotli).

---

## Implementation Plan

K = 3. P1 is the pure feature seam (native gates only), P2 the packaging + the measurement the
decision rides on, P3 the lean-artifact end-to-end proof.

### Phase 1 — the `studio` feature seam (crate-local, native gates)

1. `Cargo.toml`: add `[features] default = ["studio"]` / `studio = []` (+ a comment mirroring
   the ship-build comment style: what the feature gates and why default-on).
2. The three cfg sites: `#[cfg(feature = "studio")]` on `lib.rs:50` `mod decode`, on
   `engine.rs:323-334` `Engine::new` (attribute + fn), on `config_wire.rs:151-155`
   `encode_config_bytes`; split the `lib.rs:76-78` re-export so `encode_config_bytes` is
   feature-gated while `encode`/`decode`/`WireError` re-exports stay unconditional.
3. Drop `lerp`'s `#[wasm_bindgen]` attribute (`geometry.rs:258`) — fn stays, export goes (both
   flavors; zero JS consumers, verified).
4. Gate the test files that drive gated items: `decode_wasm_test.rs` + `config_wire_wasm_test.rs`
   get `#![cfg(feature = "studio")]` (they drive `JsValue` paths); audit `config_wire_test.rs`
   for `encode_config_bytes` references (the pure `encode`/`decode` tests stay unconditional).
5. **Test gate (objective):** `cargo test` green (default = everything, count unchanged); `cargo
   test --no-default-features` green (the pure-codec + engine tests still run — proves the seam cut
   no shared code); `cargo clippy` clean on **both** feature sets; `cargo check --target
   wasm32-unknown-unknown --no-default-features` clean (the lean flavor compiles for wasm). No
   `dead_code` allow-attributes introduced anywhere.
6. **Comprehension gate (subjective):** one unpredictable ≤3-line question.

### Phase 2 — two-artifact packaging + the footprint measurement

1. `package.json`: `build` produces **both** flavors — `dist/` (default features, unchanged command)
   and `dist-core/` (same nightly ship pipeline + `-- --no-default-features`); `build:stable` gains
   the same second leg; add an `exports` map — `"."` → `dist/`, `"./core"` → `dist-core/` — and add
   `dist-core` to `files`. `dev` stays full-flavor-only (the keystroke loop needs `new`).
2. Turbo wiring: the second output dir in the build task's `outputs`.
3. **Measure on the real ship build** (`feedback_measure_full_impl_not_probe`): raw + brotli for
   both flavors; twiggy diff of lean vs full confirming `decode.rs`, `expr::parse`/tokenize, the
   `config_wire` encode half, and the varint writers are **absent** from the lean `.wasm`; record
   the table in this RFC (the § Expected Impact estimate → measured; the <5 KB br abort criterion
   evaluated HERE).
4. `.d.ts` gates: full-flavor `.d.ts` diff vs today = exactly `−lerp`; lean `.d.ts` = full minus
   `{constructor, encode_config_bytes}`.
5. **Test gate (objective):** both builds succeed; the twiggy absence proof + the size table
   recorded; studio unaffected — `tsc --noEmit` 0, `bun test` green, `next build` ✓ (studio still
   imports `@repo/wasm-engine` = full flavor, zero import-site changes).
6. **Comprehension gate (subjective):** one ≤3-line question.

### Phase 3 — the lean artifact proven end-to-end (the production smoke)

1. `wasm-pack test --node -- --no-default-features` leg: a lean-feature wasm test proving the
   production drive pattern against the lean build — `from_config_bytes(fixture)` constructs; a
   truncated blob throws `WIRE_TRUNCATED`; `seek` + `update` + `fill_and_view`/`fill_scenery_and_view`
   yield non-empty buffers byte-identical to the same fixture on the full flavor (the two flavors
   converge — the config-wire convergence gate, now cross-flavor).
2. Wire the lean leg beside the existing `wasm-pack test --node` invocation (wherever that gate
   runs) so a future edit can't silently break the `--no-default-features` build — the compile gate
   must be a *standing* gate, not a one-time P1 check.
3. **Test gate (objective):** both wasm-pack legs green; `cargo test` (both feature sets) + clippy
   still clean.
4. **Comprehension gate (subjective):** one ≤3-line question.

> One-phase-one-MVP: P1 alone is a shippable feature seam (nothing consumes it yet; full build
> byte-identical); P2 makes the lean artifact exist with its cost/benefit measured; P3 proves the
> artifact production-drivable and pins the gate so it stays green.

### Ship obligations (post-`approved`, before commit/merge)

1. **ENGINE_FOUNDATIONS.md** — the §6/§3-decode note (whenever the config-wire ship lands it)
   gains the flavor fact: construction has two decoders, and **only the full flavor carries the
   JS-object one**; the resource index gains this RFC as landed.
2. **RFC hooks** — a future RFC adding a `#[wasm_bindgen]` export must declare **which flavor(s)**
   it lands in (the new default question this split creates).
3. **engine-config-wire.md** — its "apps/resume (decode-only) carries that +3,419 br unused:
   accepted" note gains a pointer: superseded for production by this RFC's lean flavor.

---

## Requirements

### Functional

- [ ] `dist-core/` exposes `from_config_bytes` + the full render/ride surface, and does **not**
      expose `Engine`'s JS-object constructor or `encode_config_bytes`.
- [ ] `dist/` (full flavor) is unchanged for studio: same exports minus `lerp`, zero studio
      import-site changes, live preview untouched.
- [ ] The lean flavor constructs from a `.bin` fixture and renders buffers **byte-identical** to the
      full flavor on the same config (cross-flavor convergence, P3).
- [ ] A truncated/garbage blob still fails loud with the stable `W*` codes on the lean flavor.
- [ ] `lerp` is no longer a JS export (fn retained internally).

### Non-functional

- [ ] **Both flavors measured** on the real nightly ship build — raw + brotli recorded; twiggy
      proves the authoring code absent from lean (never "assumed DCE'd").
- [ ] **No test regression**: `cargo test` count unchanged under default features; the pure codec
      stays tested under `--no-default-features` too.
- [ ] **No `dead_code` suppressions** introduced by the gating.
- [ ] **Zero new dependencies**; no renderer/GLSL/engine-binding change.
- [ ] The `--no-default-features` build is a **standing gate** (P3.2), not a one-time check.

---

## Non-goals

- **X2 `fields` / `text` wire coverage** — the lean flavor inherits X2 v1's scope (sign-less,
  field-less configs; `W4`/`W5` refusal at encode, `config_wire.rs:113-119`). Extending the wire is
  **`engine-config-wire` v1.1 (`fields`) / v2 (`text`)** territory — named follow-up RFCs, surfaced
  as OQ1 because production's real scene needs them before it can go bytes-only.
- **`apps/resume` fetch/wiring** — `scroll-ride` P3 (the production port) is the consumer RFC; this
  RFC only makes the artifact it should consume exist.
- **Gating enums / transport setters / the `fields` JS-decode member** — unmeasured micro-items
  (OQ2 revisits with P2's twiggy numbers).
- **Physically relocating Rust to `apps/studio` or a second crate** — analyzed and dominated
  (§ Fork 2).
- **A `staging` deployment pipeline** — "staging" here = the full flavor (what studio dev/preview
  runs); no new deploy infrastructure.

---

## Open Questions

- **OQ1 — when does production get `fields`/`text` on the wire? → ✅ RESOLVED (a) (Tiger,
  2026-07-05).** Ship this packaging RFC now (coverage-independent; apps/resume is unwired anyway);
  the wire follow-ups are **authored + boarded**: `.claude/tasks/config-wire-fields.md` (X2 v1.1 —
  lifts `W5`) and `.claude/tasks/engine-text-wire.md` (X2 v2 — lifts `W4`). Both must land before
  `scroll-ride` P3 cuts production over to `.bin` (recorded on scroll-ride's board row). *(Rejected:
  (b) folding `fields` in here — scope creep into the in-flight studio `fieldSpans` surface; (c)
  prod temporarily keeping the JS-object path — forfeits the decode.rs saving, against the point.)*
- **OQ2 — gate granularity v2? → ✅ NO (Tiger, 2026-07-05).** `Side`/`DividerPattern` glue, the
  transport queries, and the `fields` JS-decode member are **not** gated. P2's twiggy table is
  still recorded (the numbers go on file), but no follow-up gating is planned.
- **OQ3 — artifact surface? → ✅ `@repo/wasm-engine/core`** (Tiger, 2026-07-05) — a subpath on the
  one package (one version); the lean out-dir is `dist-core/`. *(Rejected: a separate
  `@repo/wasm-engine-prod` package — duplicate versioning for nothing.)*
- **OQ4 — feature name? → ✅ `studio`** (Tiger, 2026-07-05) — the feature names the consumer whose
  surface it gates; `default = ["studio"]`. *(The drafted `authoring`/`staging` alternatives are
  retired.)*
- **OQ5 — build cost? → ✅ BUILD BOTH IN TURBO (Tiger, 2026-07-05).** Build time is not a concern;
  the only guarded metric is what reaches the user (network load time). `turbo build` produces both
  `dist/` and `dist-core/` every run — which also keeps the `--no-default-features` gate standing
  for free (a broken lean build fails the ordinary build, not just a release).

**`OQ = ∅` — all five resolved 2026-07-05 (Tiger).** The remaining gate to `accepted` is Tiger's
explicit **`approve`** (T3): answering the OQs is not itself the approve. T4 refuses until then.

---

## Constraints

- **Full flavor byte-identical for studio** (Core Principle 13 / additive baseline) — default-on
  feature; the only intentional full-flavor surface change is `−lerp` (zero consumers, verified).
- **The test gate never shrinks** — default features carry every existing test; the lean flavor
  adds gates (compile + clippy + smoke), it never removes any (`test✓` is never deferrable).
- **Footprint measured, not assumed** (`feedback_measure_full_impl_not_probe`) — the P2 table on the
  real nightly pipeline is the deliverable the OQ2/abort decisions ride on; twiggy proves absence.
- **Fail-loud unchanged both flavors** (CP3 / PRINCIPLES §7, Foundations §6) — the untrusted-blob
  hardening (`W1`-`W6`) is production's *only* construction path; it must stay adversarial.
- **No `dead_code` suppression** (`feedback_collaboration_session_20260604`) — the cfg boundary must
  be clean: gate the module/fn, never silence a warning.
- **Determinism** (CP13) — no math, ordering, or emit change in any flavor; the cross-flavor
  byte-identical gate (P3) is the proof.
- **Shared-tree discipline** — `engine.rs`/`config_wire.rs`/`_index.md` carry concurrent in-review
  work (config-wire D=3, fieldSpans threads); scope commits explicitly
  (`feedback_scoped_commit_in_shared_tree`).

---

## References

| Topic | File / URL |
|-------|-----------|
| The X2 codec + its measured footprint deltas (baseline 191,875/70,999; encode marginal +16,608/+3,419) | `.claude/tasks/engine-config-wire.md` § P2 |
| The JS-object decoder's measured cost (≥4.9 KB br, 06-21 lower bound) | `.claude/research/engineconfig-decoder-sizing-20260621.md` §A |
| The DCE precedent (pub-but-unrooted = stripped) | `packages/wasm-engine/src/test_ext.rs:95`; engine-config-wire.md § P2 ("dead-code-eliminates until an export reaches it") |
| The two constructors converging on `from_parts` | `packages/wasm-engine/src/engine.rs:324-355` |
| `expr::parse`'s single caller | `packages/wasm-engine/src/decode.rs:467` |
| X2's `fields`/`text` refusal (the OQ1 gap) | `packages/wasm-engine/src/config_wire.rs:113-119` |
| The vestigial `lerp` export | `packages/wasm-engine/src/geometry.rs:258` |
| Production's drive pattern (ride = seek-owned + `set_velocity(0)`) | `apps/studio/components/Preview.tsx:181-217`; `apps/studio/lib/ride.ts` |
| The shared renderer surface (what both flavors must keep) | `packages/engine-binding/src/` (client.ts, passes/, webgl.ts) |
| The production port that will consume `dist-core` | `.claude/tasks/scroll-ride.md` Phase 3 |
| Foundations — the seam / construction fail-loud; the measure method | `ENGINE_FOUNDATIONS.md` §6, §14 |
| Ship-build mechanics (nightly immediate-abort; wasm-opt notes) | `packages/wasm-engine/Cargo.toml:35-62`, `package.json` |
| Feedback rules bound in this RFC | `feedback_measure_full_impl_not_probe_for_footprint.md` · `feedback_quantify_before_microoptimizing.md` · `feedback_optimization_rfc_profile_gate.md` · `feedback_whole_impl_one_file_over_by_concern_split.md` · `feedback_scoped_commit_in_shared_tree.md` |
