# Task: engine-text wire (X2 v2) — carry `text` (font + labels) on the binary wire, lift `W4`

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_index.md (the board). Add a row there for this RFC. -->

## Summary

> X2 v1 **fail-loud-refuses** a config carrying `text`/`font` (`W4` `WIRE_UNSUPPORTED`,
> `config_wire.rs:118-119`) — deliberately: the font glyph table is a larger, *separate* sub-codec,
> and the v1 RFC deferred it whole. **`engine-build-flavors` OQ1 → (a)** (Tiger 2026-07-05) makes
> this RFC the second **prerequisite for production going bytes-only**: the resume's labels are real
> content, and the lean `core` flavor's only constructor is `from_config_bytes`. This RFC encodes
> **`TextConfig` = `FontConfig` (glyph table) + `Vec<RoadLabel>`** (`contract.rs:817,832,927`) into
> the X2 frame and lifts `W4`.
>
> **Road-only (2026-07-05 re-plan, verified 2026-07-06).** `text-rendering.md` collapsed the
> `TextLabel` Road|Camera union to one `RoadLabel` and deleted `FallModifier` — the code carries
> neither (`grep`-verified, `src/`). So the wire has **no variant discriminant and no fall block**;
> every label is a `RoadLabel`. The re-plan *added* an **animation channel** (`animate:
> Option<TextAnimation>` + `shape: Option<TextShape>`, §8) that must ride the wire for the
> byte-identical guarantee — but it **reuses the shipped, tested scenery-animation codec** already in
> `config_wire.rs` (a *subset* of `write_object`'s, not a new codec — see Context).
>
> **Decided (this RFC's OQ round):** **OQ1 = inline** (the 06-21 research measured the bespoke-int
> glyph table at **~599 B** vs the 25 KB BMFont JSON — self-contained, zero API change; the cached
> `.fontbin` asset stays a later migration if routes/fonts grow). **OQ2 = px-derive glyph UVs + sv px
> metrics** (lossless, byte-exact, smallest — px-derive is the *only* option that is both
> byte-identical *and* smallest). **OQ3 = delta-`s` + codec-sorts** (the `write_object` objects idiom
> verbatim). **OQ4 = first-lands-owns-bump** (one shared `WIRE_VERSION`; whichever RFC lands first owns
> the single bump — one wire version, not two — this RFC landed first, `WIRE_VERSION` is now **2**).
> **IMPLEMENTED 2026-07-06** (both phases, executive order + T5 waiver) — see Status below.

---

## Context

- **The structs to carry** (`contract.rs`, verified 2026-07-06 — road-only):
  - `TextConfig { font: FontConfig, labels: Vec<RoadLabel> }` (`contract.rs:927`).
  - `FontConfig { scale_w, scale_h, line_height, base: f32, glyphs: Vec<GlyphRecord> }`
    (`contract.rs:817`); `GlyphRecord { id: u32, u0, v0, u1, v1 /* atlas UV 0..1 */, xoffset,
    yoffset, width, height, xadvance /* atlas px */ }` (`contract.rs:796`) — 10 numeric fields ×
    **95 glyphs** (the `minecraft_fnt.json` charset, on a **256×256** atlas) = the byte-dominant block.
  - `RoadLabel { s, lateral, elevation_m, height_m, color: [f32;3], text: String, animate:
    Option<TextAnimation>, shape: Option<TextShape> }` (`contract.rs:832`) — **one struct, no union**.
    `TextAnimation { height_m, lateral, elevation_m, s: Option<PropertyAnimation> }` (`:868`);
    `TextShape { t: Option<ShapeParam>, s, lateral, elevation_m: Option<ShapeBinding> }` (`:904`) —
    the **`SceneryAnimation`/`SceneryShape` twins**, text's 4 props, distance-driven, no oscillation (§8).
- **The animation channel is a REUSE, not a new codec (verified `config_wire.rs`):** the scenery path
  already encodes the identical structs — leaf codecs `write_prop_anim`/`read_prop_anim`
  (`:266`/`:687`, take `&PropertyAnimation` directly), the keyframe chain `[Keyframe; KEYFRAMES_MAX]`
  with the `W1` bound-before-write (`:698`), `write_program`/`read_program`+`read_instr` for the
  compiled shape expr with the `W6` stack-valid re-proof (`:347`/`:818`), `read_binding` (`:801`).
  Text needs only the **wrappers** — a `write_animate`/`write_shape` that iterate `TextPropKind`
  (4 props) instead of `PropKind` and **drop** `write_oscillate` (`:299`, text cut oscillation).
  `TextShape`'s 4 slots (`t,s,lateral,elevation_m`) match `write_shape`'s flag layout (`:323-326`) exactly.
- **What refuses today:** `encode` → `Err(Unsupported("text"))` (`config_wire.rs:118-119`;
  `WireError::Unsupported` `:72` → `WIRE_UNSUPPORTED` `:85`); decode always yields `text: None`
  (`:510`). The JS-object path decodes text fine — the same asymmetry `config-wire-fields` fixes for fields.
- **The measurement behind OQ1 = inline:** the 06-21 research (§D,
  `engineconfig-decoder-sizing-20260621.md`) measured the font table as *the* biggest binary win —
  25 KB BMFont JSON → **~599 B** bespoke-int. At 599 B, inline costs only ~0.6 KB per route `.bin`
  and stays self-contained: the one pure `from_config_bytes(config)` constructor is unchanged, with
  no fetch-ordering / 404 / version-skew failure surface. The cached `.fontbin` asset (fetch-once,
  ~`(N−1)×599 B` saved) wins only if routes multiply or fonts grow — **deferred as a later
  migration** (font is a pure fn of `FontConfig`; inline→asset does not touch the struct).
- **The `s`-delta precedent (OQ3):** `write_object` already delta-codes `qm(object.s - prev_s)`
  ("delta from the previous (sorted) object") — `RoadLabel.s` follows it verbatim, the codec sorting
  labels by `s` at encode (Tiger 2026-07-06). The clustered "bunch of text at long intervals" usage
  is delta's home turf (dense within a cluster ⇒ small Δ ⇒ 1 B); sorted + unsigned varint is
  provably never larger than absolute.
- **Validation:** decode re-enters the same `validate_text` (T1–T8) + glyph sort via `from_parts` —
  the convergence-by-construction property both existing paths share.

---

## Decision

Encode `text` as an optional frame section (presence byte, the `scenery` idiom). **Road-only**; the
label body follows `write_object` (presence-byte header, delta-`s`, then the reused animate/shape blocks):

```
text : u8 present (0 ⇒ None; else:)
  font   : scale_w f32 · scale_h f32 · line_height qd · base qd
           glyphs : uv count, per glyph:
             id uv (codepoint) · x,y atlas-px u8 → derive u0,v0,u1,v1 = {x,y,x+w,y+h}/scaleW (byte-exact, POT-guarded)
             xoffset/yoffset/width/height/xadvance (atlas px — small ints, sv)
  labels : uv count, SORTED by s at encode (codec-sorts, OQ3). per label:
           header u8 = bit0 animate.is_some | bit1 shape.is_some     # write_object idiom, no variant/fall
           s qm  (Δ from previous sorted label — OQ3)  · lateral qm · elevationM qm · heightM qm
             · color r,g,b u8 (×255, the dividerColor grain) · text str
             · if animate: write_animate  ⎫ REUSE config_wire.rs scenery codec
             · if shape:   write_shape    ⎭  (TextPropKind 4 props; no oscillation)
```

`str` = the existing `uv(len)` + UTF-8 primitive; label text is real content and stays lossless. The
`animate`/`shape` blocks call the **shipped** `write_animate`/`write_shape` sub-codec (Context) — no
variant discriminant, no `fall` (both removed from the code). `W4` is deleted from `encode`;
`WireError::Unsupported` retires once both this and `config-wire-fields` land.

---

## Implementation Plan (K = 2, sketch — firm at this RFC's own OQ round)

### Phase 1 — the pure codec section (native)

1. `config_wire.rs`: `write_text`/`read_text` (+ font glyph-table + `RoadLabel` sub-writers/readers);
   the label body **reuses** `write_animate`/`write_shape` (Context) behind a `TextPropKind` wrapper —
   no new keyframe/expr codec. Delete the `W4` refusal. Byte-exact fixture + edge fixtures (no-text ·
   font-only/empty-labels · animate-only · shape-only · both · neither (byte-identical const path) ·
   empty string · non-ASCII UTF-8 label · single-label (the delta seed) · truncation at every new
   prefix · a hostile glyph/keyframe count past the buffer — bound-before-alloc, the `W1`/`W6` guards ·
   a non-POT atlas / non-integer glyph metric — the encode guard fails loud).
2. **Test gate (objective):** `cargo test` green — round-trip **byte-exact** (glyph UVs derived
   byte-identical via px; label text byte-exact; animate/shape round-trip via the shared codec); a
   non-POT atlas / non-integer glyph metric throws its `W`-code; every-prefix truncation `Err(W1)`;
   a hostile shape program `Err(W6)`; `clippy` clean.
3. **Comprehension gate (subjective):** one ≤3-line question (or booked to `D` under waiver).

### Phase 2 — the wasm gate + studio (OQ1 = inline, no asset seam)

1. `wasm-pack test --node`: a text-carrying config via bytes builds an engine **byte-identical**
   (`text_draw_ranges` + text buffers after `fill_text_*`) to the JS-object path — including an
   animated label (`animate`/`shape` resolved identically both paths); a bad glyph/label/shape blob
   throws the `T*`/`W*` code across the seam. **Inline** ⇒ the one `from_config_bytes(config)`
   constructor is unchanged (no fetch / `set_font` seam).
2. Studio: `.bin` export covers sign-carrying configs (the ExportPanel "needs font" guard becomes the
   encode path); verify-import round-trips.
3. **Footprint recorded** on the ship build (this section is bigger than fields' — strings + glyph
   table; the animate/shape codec is already resident from scenery; recorded, never assumed).
4. **Test gate (objective):** wasm-pack legs green; `cargo test` + clippy clean; studio gates green;
   footprint delta recorded.
5. **Comprehension gate (subjective):** one ≤3-line question.

---

## Non-goals

- **Changing text semantics/validation** — T1–T8, layout, the animation channel (§8), and the render
  pass are untouched; carrier change only.
- **Re-adding the camera anchor / `fall`** — removed from the code (`text-rendering.md` P1); the wire
  is road-only to match. Not this RFC's concern.
- **A font *file* format** (`.fnt`/BMFont replacement) — the wire carries the already-validated
  `FontConfig` struct; how studio sources it (`minecraft_fnt.json`, 25 KB → ~599 B) is unchanged.
- **A cached `.fontbin` asset** — OQ1 chose inline; the separate-asset form is a later migration, not v2.
- **Multi-font support** — one `font` per config, as the struct has today.

---

## Open Questions

- **OQ1 — font placement — RESOLVED (i) inline (Tiger 2026-07-06).** The ~599 B glyph table rides
  every route `.bin`: self-contained, the one `from_config_bytes(config)` constructor unchanged, no
  fetch-ordering / 404 / version-skew failure surface. The `.fontbin` cached asset (fetch-once,
  ~`(N−1)×599 B` saved) is a **later migration** if routes multiply / fonts grow — reversible (font
  is a pure fn of `FontConfig`).
- **OQ2 — glyph/px encoding — RESOLVED px-derive + sv (Tiger 2026-07-06).** Both categories are
  **lossless, byte-exact, and smallest** — no lossy grain survives (③ Camera-NDC dropped: Camera removed):
  - ① glyph UV rect — **store `x,y` atlas-px as u8, derive `u0,v0,u1,v1 = {x, y, x+width, y+height} /
    scaleW` at decode** (2 B/glyph vs 8 B u16 vs 16 B f32; `width,height` ride ②, so ① adds only `x,y`).
    Byte-**identical** to the JS path because `scaleW = 256` is POT (`x/256` exact + invertible in f32).
    This is why px-derive beats **u16**: u16 is *lossy* → the emitted text buffers would **not** be
    byte-identical (failing P2) *and* it is bigger; px-derive keeps the clean byte-identical gate **and**
    is smallest. **f32** is byte-identical too but 8× the UV bytes.
  - ② atlas-px metrics (`xoffset/yoffset/width/height/xadvance`) — **sv** (integers → 1 B, lossless;
    f32 is 4 B for no gain).
  - **Encode guard (fail-loud, Core Principle 3):** assert `u0·scaleW` and the px metrics are exact
    non-negative integers that fit — a non-POT atlas / non-integer metric throws a `W`-code rather than
    silently drifting off byte-identical. If a future font needs a non-POT atlas, ① falls back to f32.
- **OQ3 — label `s` — RESOLVED delta + codec-sorts (Tiger 2026-07-06).** `qm(s − prev_s)`, the
  `write_object` objects idiom verbatim; the encoder sorts labels by `s` (author order is free).
  Fits the clustered "bunch of text at long intervals" pattern; provably never larger than absolute
  (sorted + unsigned varint). Reversible codec-only change.
- **OQ4 — version coordination with `config-wire-fields` — RESOLVED first-lands-owns-bump (Tiger
  2026-07-06).** One shared `WIRE_VERSION`; whichever of the two RFCs lands first **owns the single
  bump** and the other builds on the already-bumped version (no second bump, no dual-accept, no
  section-presence scheme). Symmetric with `config-wire-fields` OQ1 — the two stay one wire version,
  not two. The second-lander reads the current `WIRE_VERSION` at implement time; no coordination
  artifact beyond that constant.
- **Animation encoding — SETTLED by reuse (no OQ).** `animate`/`shape` call the shipped scenery
  `write_animate`/`write_shape` codec (Context); the only text-specifics are the `TextPropKind`
  wrapper + `heightM`'s grain (folds into OQ2's method). No design fork remains.

> **Status:** **IMPLEMENTED (2026-07-06)** — both phases built under Tiger's executive order + T5
> waiver (the order IS the `accept`+`begin`); `WIRE_VERSION` bumped 1→2 (first-lands-owns-bump, OQ4).
> Gates green both flavors (cargo/clippy/wasm-pack/fmt); real ship-build footprint measured. Progress
> narrative + debt `D` on the board (`_index.md`), not here (RFC stays the decision record).

---

## References

| Topic | File / URL |
|-------|-----------|
| The X2 frame + encode idiom this section extends | `.claude/tasks/engine-config-wire.md` § Sub-tasks |
| The `W4` refusal to lift; the always-`None` decode | `packages/wasm-engine/src/config_wire.rs:118-119,510` |
| The structs carried (`TextConfig`/`FontConfig`/`GlyphRecord`/`RoadLabel` + `TextAnimation`/`TextShape`) | `packages/wasm-engine/src/contract.rs:796,817,832,868,904,927` |
| The reused scenery animation codec (`write_animate`/`write_shape`/`write_prop_anim`/`write_program`) | `config_wire.rs:207,251,266,322,347` (+ reads `:676,687,773,801,818`) |
| The road-only re-plan that removed Camera/fall + added the animation channel | `.claude/tasks/text-rendering.md` §8–§9, P1 |
| Text validation the decode re-enters (T1–T8) | `contract.rs` `validate_text`; contract `engine-text.v1.md` |
| The font-table measurement (25 KB BMFont → ~599 B bespoke-int) | `.claude/research/engineconfig-decoder-sizing-20260621.md` §D |
| The decision that queued this RFC (OQ1 → a) | `.claude/tasks/engine-build-flavors.md` § Open Questions |
| The sibling wire extension (version-byte coordination) | `.claude/tasks/config-wire-fields.md` OQ1 |
| The consumer it unblocks | `.claude/tasks/scroll-ride.md` Phase 3 (production `.bin` cutover) |
| Foundations — the seam / fail-loud construction; the varint codec idiom | `ENGINE_FOUNDATIONS.md` §6, §3 hook |
| Codec edge-fixture discipline | `memory/feedback_codec_twin_pin_edge_cases.md` |
