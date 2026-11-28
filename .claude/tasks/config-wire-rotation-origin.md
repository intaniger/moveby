# Task: Carry `rotationOrigin` on the X2 wire (`config_wire.rs`) — WIRE_VERSION 3→4

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_index.md (the board). Add a row there for this RFC. -->

## Summary

> `scenery-rotation-origin` (implemented, 2/2, `7af1055`) added `SceneryObject.rotation_origin: [f32; 2]`
> to the JS-object decode path, but shipped its X2 wire half as **Option-B: default-on-read, documented
> skip-on-write** — the object header byte in `config_wire.rs` is **saturated** (8/8 bits are presence
> flags: `animate`/`oscillate`/`shape`/`elevation`/`scale`/`rotation`/`pitch`/`roll`), so there was no free
> bit to signal the pivot's presence without a version bump, and that RFC explicitly deferred the bump to
> **"the config-wire row's follow-up"** (`config_wire.rs:280-282`, `:962-969`, pinned by
> `wire_does_not_carry_rotation_origin`). Today a windmill/hinge/pendant authored via `rotationOrigin` in
> the studio (the JS-object `new Engine` path) **silently flattens to the foot pivot** the moment it
> crosses the X2 wire — a `.bin` export, or any future `apps/resume` fetch, loses the pivot. This RFC is
> that follow-up: it widens the per-object header **1→2 bytes** (bit 8 = `hasOrigin`, 7 bits reserved
> headroom) under a new **`WIRE_VERSION 3→4`**, and carries the pivot as **two `u8` fractions, scale 254**
> — chosen (not 255) so the studio's own 3×3 anchor-grid picker's nine `{0, 0.5, 1}²` points round-trip
> **byte-exact**, with every other value bounded to **≤1/254 (½-grain ≈ 0.00197)** absolute error, the same
> lossy-but-bounded category as the wire's existing `divider_color` (×255). **No new `WireError` variant is
> needed** — a hostile/out-of-range origin byte is caught by the **existing** `SceneryError::Origin`
> (`SCENERY_ORIGIN`, `contract.rs:826`) the same way a hostile `fields` entry is caught by the existing E1–E5
> validators: `config_wire::decode` reconstructs the raw struct, `from_parts`'s shared `validate_scenery`
> re-validates it — convergence, not duplication (the `config-wire-fields` precedent, `contract.rs:820-827`).

---

## Context

**What exists today** (verified against the current tree, all three files read this session):

```
studio ObjectsPanel 3×3 OriginPicker ──► SpriteObject.rotationOrigin ──► adapter.ts ──► JS object
                                                                                          │
                              ┌───────────────────────────────────────────────────────────┴──────────────┐
                              ▼ new Engine(jsObject)                                                       ▼ encode_config_bytes / from_config_bytes
                    decode.rs opt_f32_array::<2>                                              config_wire.rs write_object / read_object
                    default [0.5,0.0] — CARRIES the pivot                                     header byte SATURATED (8/8 bits) — DROPS the pivot
                              │                                                                             │
                              ▼                                                                             ▼
                    Engine::from_parts → validate_scenery (O11)                               read_object hardcodes rotation_origin: [0.5, 0.0]
                    a rolled card pivots about the AUTHORED point                              a rolled card ALWAYS pivots about the FOOT
```

- `write_object` (`config_wire.rs:247-292`) builds an 8-bit `header` where every bit is already a presence
  flag (`config_wire.rs:253-260`); the comment at `:280-282` states plainly: *"`rotation_origin` is
  deliberately NOT written — the header byte is saturated (8/8 presence bits), so carrying the pivot needs
  a `WIRE_VERSION` 2→3 bump."* `read_object` (`:908-974`) mirrors this: the struct literal at `:969` always
  writes the constant `[0.5, 0.0]`, with a comment repeating the same gap (`:962-969`) and citing this RFC's
  predecessor's own deferral (`scenery-rotation-origin §Dependency`).
- **The version number in that comment is now stale.** `WIRE_VERSION` (`config_wire.rs:75`) is **3**, not
  2 — `config-wire-fields`'s v1.2 addendum (field-owned atlas, **implemented, uncommitted**) consumed the
  2→3 bump for an unrelated reason (a `fields_atlas` section). So the bump this RFC needs is **3→4**, not
  the 2→3 both sibling RFCs anticipated — the saturated-header problem is unchanged, but the version
  arithmetic in their prose has drifted (fixed in this RFC's sibling-doc edits, below).
- `SceneryObject`'s field order (`contract.rs:164-201`) is `s, lateral, sprite, elevation_m, scale,
  rotation_deg, pitch_deg, roll_deg, rotation_origin, animate, oscillate, shape` — `rotation_origin` sits
  **between `roll_deg` and `animate`**, the position this RFC's frame slots it into (the established "frame
  order = struct order" convention, `config_wire.rs:407-410`'s comment on the `fields` section).
- **The existing O-check already covers a decoded value** — `validate_scenery` (`contract.rs:818-828`)
  rejects a non-finite or out-of-`[0,1]` `rotation_origin` with `SceneryError::Origin` → `"SCENERY_ORIGIN"`
  (`contract.rs:604`), and `Engine::from_config_bytes` (`engine.rs:363-374`) calls the **same** `from_parts`
  the JS-object `new Engine` (`engine.rs:341-351`) calls. So a decoded origin never bypasses validation —
  it just isn't range-checked a second time *inside* `config_wire::decode` itself, exactly the pattern
  `read_field_span`/`read_lane_span` already use for E1–E5/O-checks (verified: neither calls a validator,
  both defer to `from_parts`, `config_wire.rs:846-869`, `:1183-1207`).
- The `divider_color` field is the wire's only existing **`[0,1]`-fraction-to-`u8`** precedent:
  `(component.clamp(0.0, 1.0) * 255.0).round() as u8` on write, `f32::from(byte) / 255.0` on read
  (`config_wire.rs:211-213`, `:854-856`) — the grain this RFC's `originX`/`originY` reuses, tuned to 254 (below).

**Why this is a real gap, not a cosmetic one.** `scenery-rotation-origin`'s own Non-goals section already
names the honest boundary: *"a windmill authored + previewed in studio... does not reach the resume's
binary-wire ship path"* — the wire is the **production** consumer path (`engine-config-wire.md`'s own
Summary: studio `.bin` export is the v1 consumer; a production `apps/resume` fetch is the natural next
step). Until this RFC lands, every `.bin` an author exports is **silently correct in shape, silently wrong
in pivot** for any object whose author picked a non-default origin — the studio preview (JS-object path)
shows a spinning wheel; the exported `.bin`, decoded, shows a metronome. This is exactly the class of
divergence the "coexist" decision in `engine-config-wire.md` OQ2 accepted as a *cost to watch*, not a
permanent gap.

---

## Decision

Bump **`WIRE_VERSION` 3 → 4** (this row owns the bump — the "first-lands-owns-bump" precedent already used
twice: `engine-text-wire` owned 1→2, `config-wire-fields`'s v1.2 addendum owned 2→3). Under v4:

1. **Widen the per-object header from 1 byte to 2.** Byte 0 keeps its current 8 flags, byte-for-byte
   unchanged (`config_wire.rs:253-260`). Byte 1 is new: **bit 0 = `hasOrigin`** (`rotation_origin != [0.5,
   0.0]`, the same float-equality-against-the-exact-default idiom already used for `has_elevation`/
   `has_scale`/etc.), **bits 1–7 reserved** (written `0`, ignored on read) — headroom for the *next* single-
   flag scenery-object addition, so it does not have to repeat this RFC's own header-widening bump.
2. **Carry the origin as two `u8` fractions, scale 254** (not 255): `qo(v) = round(clamp(v,0,1)·254)`,
   decoded `v = byte / 254.0`. **254, not 255, is the deliberate choice** — it is divisible by 2, so the
   studio 3×3 `OriginPicker`'s nine `{0, 0.5, 1}²` grid points survive the round-trip **byte-exact** (derived
   below), while every other authored value (a clock-hand fine-numeric entry) is bounded to `≤1/254`
   absolute error — the same lossy-but-bounded category as `divider_color`'s existing `×255` (`config_wire.rs:211-213`),
   just re-tuned so the common case (the picker) is exact. Written/read **only when `hasOrigin`** — a
   default-origin object costs exactly the 1 new header byte, nothing more.
3. **No new `WireError` variant.** A corrupted/hostile origin byte (e.g. `255 → 255/254 ≈ 1.0039`, out of
   `[0,1]`) is **not** range-checked inside `decode` — it is caught by the **existing**
   `validate_scenery`/`SceneryError::Origin` (`SCENERY_ORIGIN`) the moment `from_parts` runs, identically for
   both the JS-object and bytes constructors. This mirrors the `fields`/E1–E5 precedent exactly (verified
   above) — `decode` reconstructs the raw struct; downstream validation is shared, not duplicated.
4. **Frame position: right after `roll_deg`, before `animate`** — matching `SceneryObject`'s own field order
   (`contract.rs:164-201`), the same convention the `fields`/`fields_atlas` sections already follow.

**Byte-identical baseline, honestly scoped.** This is **not** byte-identical to v3 for *any* scenery object
(every object gains the +1 header byte) — that is exactly what the version bump is for, and `decode`
rejects a v3 blob outright (`WireError::Version`) rather than silently misreading it. What **is** preserved:
a default-origin object costs the *minimum* possible tax (+1 byte) under the new version, and the anchor-
grid's nine canonical points round-trip with **zero** quantization error.

---

## Architecture / Design

### Why 254, not 255 — the derivation (Core Principle 2, before code)

`0.5 × 254 = 127.0` exactly (both operands exactly representable in `f32`; the product `127.0` is exactly
representable too) → `round(127.0) = 127`. Decoding: `127.0 / 254.0`. Since `254 = 2 × 127`, the exact
mathematical quotient is `1/2`, which **is** exactly representable in binary floating point (`0.5 = 2⁻¹`) —
IEEE-754 division rounds to the nearest representable value, and the exact answer is already representable,
so the division is **exact**: `127.0f32 / 254.0f32 == 0.5f32` bit-for-bit. The two edges are trivial:
`0 × 254 = 0 → 0/254 = 0.0` exact; `1 × 254 = 254 → 254/254 = 1.0` exact. So **all nine** `{originX, originY}
∈ {0, 0.5, 1}²` combinations — the studio's entire 3×3 `OriginPicker` surface — round-trip with **zero**
loss. Under `×255`, `0.5 × 255 = 127.5 → round = 128 → 128/255 ≈ 0.501960...` — off by `~0.00196`, small but
needless for the picker's own canonical points. 254 costs nothing extra (still one `u8`, range `0..=254`,
`255` simply never emitted) and removes that needless drift.

### The quantization bound (the correctness contract, extending the wire's existing table)

```
q(v) = round(v · 254) / 254         |v − q(v)| ≤ ½ / 254 ≈ 0.00197     (absolute, in the [0,1] fraction unit)
```

Translated to a worst-case **metre** pivot error, via the pivot math `scenery-rotation-origin.md` already
derived (`px = (originX−0.5)·2·half_w`, `py = originY·height`):

```
|Δpx| ≤ (1/254) · 2 · half_w = half_w / 127        e.g. half_w = 1 m  ⇒  ≤ 7.9 mm
|Δpy| ≤ (1/254) · height                            e.g. height = 2 m  ⇒  ≤ 7.9 mm
```

— the same order of magnitude as the wire's existing metre grain (5 mm, `engine-config-wire.md`'s grain
table), and **zero** at every anchor-grid point (above). Stated once here; no new grain category is
introduced (`originX`/`originY` reuse the `divider_color` `u8`-fraction idiom, re-tuned).

### Why not the alternatives

| Option | Verdict | Reason |
|---|---|---|
| **2-byte header, bit 8 = `hasOrigin`, `u8×254` fractions** (chosen) | ✅ | Minimal: +1 B default, +3 B non-default; reuses the `divider_color` `u8`-fraction idiom (no new primitive); 254 makes the picker's own 9 points exact; no new `WireError` (reuses the existing `SCENERY_ORIGIN`). |
| Keep 1-byte header, steal a bit from an existing flag | ✗ | Every one of the 8 bits is already load-bearing and independent (animate/oscillate/shape/elevation/scale/rotation/pitch/roll can co-occur in any combination) — there is no spare combination to overload without ambiguity. |
| `u8 × 255` (the literal `divider_color` grain, unmodified) | ✗ | Works, but the picker's center/edge values (`0.5`) drift by `~0.002` for no reason — a one-line tuning (254) removes that drift at zero extra cost. |
| A `qm`-style zigzag varint for the origin | ✗ | Origin is a **bounded, non-negative** `[0,1]` fraction — a signed zigzag varint is the wrong shape (built for unbounded deltas) and costs the same or more bytes for a narrower domain; the `u8`-fraction idiom already fits exactly. |
| A new `WireError::OriginOutOfRange` variant, checked inside `decode` | ✗ | Duplicates a check `from_parts`'s `validate_scenery` already performs identically for both constructors (the `fields`/E1–E5 precedent) — `decode`'s job is reconstructing the raw struct, not re-validating it (consistent with every other decoded field). |
| Widen the header unconditionally to carry ALL future scenery flags at once (e.g. `u16` with several new bits pre-allocated for hypothetical fields) | ✗ | Speculative — no other flag is currently pending; the 7 reserved bits already give the *next* single-flag addition its own version-bump-free byte, without inventing flags for features that don't exist yet. |

### Sequencing — this RFC must land on top of `WIRE_VERSION 3`

`config-wire-fields`'s v1.2 addendum (field-owned atlas) currently **occupies** `WIRE_VERSION 3`, and is
**implemented but uncommitted**. This RFC's 3→4 bump is only valid once that addendum's v3 layout is the
actual landed baseline — if this RFC's phase 1 starts before that addendum commits, the two would be
racing for the same version number (a literal collision, not a soft one). This is a **board-level
sequencing fact**, not a design fork: the Decision above does not change based on when it lands, only
*when it may begin*.

---

## Implementation Plan

K = 2, mirroring `config-wire-fields`/`engine-text-wire`'s own build order (pure codec first, engine+studio
consequence second).

### Phase 1 — The pure codec (Rust `config_wire.rs`, native `cargo test`)

1. Bump `WIRE_VERSION` to `4` (with the module-doc versioned-changelog comment extended, the
   `config_wire.rs:63-74` precedent).
2. In `write_object`: compute `has_origin = object.rotation_origin != [0.5, 0.0]`; push a second header
   byte `u8::from(has_origin)` (bits 1–7 zero); after `roll_deg`'s conditional write, if `has_origin` write
   `qo(originX)` then `qo(originY)`.
3. Add the `qo`/`qo`-read primitives (`write`: `(v.clamp(0.0,1.0) * 254.0).round() as u8`; `read`:
   `f32::from(byte) / 254.0`), beside the existing `qm`/`qd`/`qs` primitives.
4. In `read_object`: read the second header byte; if bit 0 set, read two origin bytes via the new reader;
   else use the literal `[0.5, 0.0]` default (replacing the current hardcoded-always constant).
5. Update the existing hand-built byte-exact fixtures (they predate this frame change — expected breakage,
   the same "fixed 3 pre-existing hand-built byte-array tests" precedent `config-wire-fields`'s P1 hit).
6. **Test gate (objective):** `cargo test` green, adding —
   - `wire_default_origin_costs_one_reserved_byte` — encode an object with `[0.5,0.0]`, assert the encoded
     length is exactly 1 byte longer than the pre-this-RFC v3 encoding of the same object (header1 only).
   - `wire_anchor_grid_origin_round_trips_byte_exact` — all 9 `{0,0.5,1}²` combinations decode to the
     *exact* authored floats (proves the 254 derivation, not just "close").
   - `wire_origin_grain_bound_holds` — a property test over random `v ∈ [0,1]`: `|v − decode(encode(v))| ≤
     1/254`.
   - `wire_hostile_origin_byte_passes_through_decode_unvalidated` — feed a raw origin byte of `255`
     (`255/254 ≈ 1.0039`, out of `[0,1]`) through `config_wire::decode` directly and assert it **succeeds**,
     returning the out-of-range float unmodified — documenting that `decode` does not itself gate the
     range (the convergence-not-duplication design point), deferring the reject to Phase 2's `from_parts` gate.
   - Extend the existing exhaustive prefix-truncation sweep to cover the two new header/origin bytes (every
     prefix of a valid blob → `Err(Truncated)`, never a panic).
   - Plus `clippy` clean.
7. **Comprehension gate (subjective):** AI asks one unpredictable ≤3-line question.

### Phase 2 — Engine convergence + the `SCENERY_ORIGIN` seam test + studio pin retirement

1. No new `#[wasm_bindgen]` surface — `Engine::from_config_bytes`/`encode_config_bytes` (`engine.rs:363`,
   `config_wire.rs:200`) are unchanged code; only the `config_wire::encode`/`decode` bodies they call
   changed. Verify (not assume) the `.d.ts` is byte-identical.
2. **Test gate (objective):** `wasm-pack test --node` green —
   - `bytes_path_origin_matches_js_object_path` — a scenery object with a non-default `rotationOrigin`,
     built via `new Engine(jsObject)` vs `Engine::from_config_bytes(encode_config_bytes(jsObject))`; assert
     `scenery_buffer()`/`vertex_buffer()` byte-identical (extends the existing convergence test class,
     `config-wire-fields`'s `bytes_path_fields_matches_js_object_path` precedent).
   - `hostile_origin_byte_throws_scenery_origin_across_seam` — a hand-built v4 blob with an out-of-range
     origin byte (`255`) thrown through `Engine::from_config_bytes`, asserting the seam surfaces
     `"SCENERY_ORIGIN"` (the existing code, unchanged) — the wasm-level proof that Phase 1's "unvalidated at
     decode" claim converges correctly downstream (mirrors `atlas_cell_field_without_atlas_throws_field_atlas_cell`).
   - **Footprint MEASURED, not assumed** (`feedback_measure_full_impl_not_probe_for_footprint`) — real
     nightly ship build, before/after, raw + brotli, both flavors. Expected small (a widened header + one
     new 1-byte primitive, no new algorithm), but reported as a number, not asserted as "~0".
   - `cargo test`/clippy clean; GL-spy bun suite unchanged (no renderer/shader touch).
3. **Studio consequence (no UI change — the picker already ships from `scenery-rotation-origin` P2):**
   retire/rewrite `wire_does_not_carry_rotation_origin` (it becomes false the moment this RFC lands) —
   replace with a positive pin that a studio-authored non-default origin survives a real `.bin`
   export→import round-trip. `ExportPanel`'s existing "Download .bin" / "Verify .bin" flow needs **no new
   code** — it already calls `encode_config_bytes`/`from_config_bytes`; only its *test coverage* changes.
4. **Test gate (objective):** studio `tsc --noEmit` 0 · `bun test` green (the retired pin removed, the new
   round-trip pin added) · `eslint` on the changeset · `next build` ✓.
5. **Comprehension gate (subjective):** one ≤3-line question.

> One-phase-one-MVP: Phase 1 alone is a shippable, fully-tested wire extension (any client can encode/decode
> the pivot); Phase 2 proves the engine converges on it and retires the sibling RFC's now-stale "does not
> carry" pin.

### Ship obligations (post-`approved`, before commit/merge)

Per the project's Ship discipline (`engine-config-wire.md`'s own precedent): landing this RFC must —
1. Update the `config_wire.rs` module-doc versioned-changelog comment (the `v2`/`v3` pattern at
   `config_wire.rs:66-74`) with a `v4` entry naming this RFC.
2. Update the two stale comments this RFC resolves: `write_object`'s `:280-282` and `read_object`'s
   `:962-969` (both currently describe the gap this RFC closes — they become stale the moment it lands,
   the exact class of drift `config-wire-fields`'s hardening pass already fixed once in this file's sibling docs).
3. Retire `wire_does_not_carry_rotation_origin` in the studio suite (Phase 2 step 3, above).
4. No `ENGINE_FOUNDATIONS.md` update is needed beyond what `engine-config-wire`'s own ship step already
   covers (the "two decoders converge on one struct" fact does not change; only the wire's frame layout does).

---

## Requirements

### Functional

- [ ] A `SceneryObject` with a non-default `rotationOrigin` round-trips through `encode`/`decode` within
      the stated grain (`≤1/254` per axis); the studio 3×3 anchor-grid's nine points round-trip byte-exact.
- [ ] A default-origin object costs exactly **+1 byte** (the new header byte) versus a v4 frame with no
      origin carriage at all.
- [ ] `Engine::from_config_bytes` and `new Engine(jsObject)` converge byte-identically on the **same**
      non-default-origin config (`scenery_buffer`/`vertex_buffer`).
- [ ] An out-of-range decoded origin throws the **existing** `SCENERY_ORIGIN` code across the wasm seam —
      no new `WireError` variant.
- [ ] An unknown/mismatched leading version byte (a v3 blob read by the v4 decoder, or vice versa) is
      rejected `WIRE_VERSION`, never silently misread.

### Non-functional

- [ ] **Bounded loss** — `|v − q(v)| ≤ 1/254` per axis, property-tested; exact at all 9 anchor-grid points.
- [ ] **Footprint measured** — the real-build WASM delta (raw + brotli) is reported, not assumed to be "~0".
- [ ] **No new wire error surface** — reuses `SceneryError::Origin`/`SCENERY_ORIGIN` via the shared
      `from_parts` validation path (convergence, not duplication).
- [ ] **Determinism** — `encode`/`decode` remain pure functions of the config; origin carriage does not
      depend on object order (it is per-object, orthogonal to the Δ-`s` sort).
- [ ] **No renderer/GLSL/shader/studio-UI change** — construction-time wire-codec extension only; the
      `OriginPicker` UI already exists (`scenery-rotation-origin` P2).

---

## Non-goals

- **Re-opening `scenery-rotation-origin`'s OQ2** (bounded-vs-external pivots) — untouched; this RFC only
  carries the already-bounded `[0,1]×[0,1]` value on the wire.
- **A studio UI change** — the 3×3 `OriginPicker` + numeric fields already ship (`scenery-rotation-origin`
  P2); this RFC only makes the existing `.bin` export/import actually preserve what that UI already sets.
- **Pre-allocating flags for other, not-yet-proposed scenery-object properties** — the 7 reserved bits in
  the new header byte are headroom for *whichever* single-flag addition comes next; this RFC does not
  guess what that will be.
- **Changing the JS-object `decode.rs` path** — untouched; `opt_f32_array::<2>` already carries the pivot
  correctly on that path (`scenery-rotation-origin` P1).
- **A production `apps/resume` fetch pipeline** — this RFC closes the wire's completeness gap; wiring an
  actual production fetch remains `engine-config-wire.md`'s own stated Non-goal, unaffected.

---

## Open Questions

**None.** Every fork this RFC touches is closed by a reused precedent already verified in the current tree:
the header-widening mechanism (a reserved-bit byte, the `fields`/`fields_atlas` frame-extension style), the
grain (the `divider_color` `u8`-fraction idiom, re-tuned to 254 with the exactness derived above), and the
error surface (the existing `SCENERY_ORIGIN`, via the established decode-reconstructs/`from_parts`-validates
split). The only non-design item is **sequencing** — this RFC's 3→4 bump requires `config-wire-fields`'s
v1.2 addendum (currently occupying v3, implemented but uncommitted) to land first — a board scheduling fact,
not an open design question.

---

## Constraints

- **Version-owning sequencing** — the 3→4 bump is only valid once `WIRE_VERSION 3` (the field-owned-atlas
  addendum) is the actual committed baseline; starting Phase 1 before that lands risks a version-number
  race (flagged as a hard board collision, not soft).
- **No new wire error surface** — a decoded origin is validated **only** via the existing
  `SceneryError::Origin`/`SCENERY_ORIGIN`, reached through the shared `from_parts` path both constructors
  call — never a second, wire-local range check.
- **Bounded, documented loss** (Core Principle 2) — the `1/254` grain bound is stated and property-tested;
  exactness at the anchor-grid's 9 points is a derived, verified consequence of choosing 254, not an
  incidental claim.
- **Footprint measured, not assumed** (`feedback_measure_full_impl_not_probe_for_footprint`) — even though
  the expected delta is small (one header byte + one primitive), it is reported from a real build.
- **Frame order = struct order** — the origin slots between `roll_deg` and `animate`, matching
  `contract.rs`'s own field order (the `fields`/`fields_atlas` precedent).
- **No renderer / shader / studio-UI touch** — construction-time codec extension only.
- **Determinism by construction** — origin carriage is a pure per-object fact, independent of sort/order.

---

## Sub-tasks

**P1 — the widened object frame** (`write_object`/`read_object`, `config_wire.rs`):

```rust
// write_object — after the existing 8-bit `header` (unchanged), a NEW second header byte:
let has_origin = object.rotation_origin != [0.5, 0.0];
let header2 = u8::from(has_origin);           // bits 1-7 reserved (0) — headroom for the next single flag
buf.push(header);
buf.push(header2);
write_u16(buf, object.sprite);
qm(buf, object.s - prev_s);
qm(buf, object.lateral);
// … elevation / scale / rotation / pitch / roll, unchanged …
if has_origin {
    qo(buf, object.rotation_origin[0]);
    qo(buf, object.rotation_origin[1]);
}
// … animate / oscillate / shape, unchanged …
```

```rust
// qo/qo-read — the divider_color u8-fraction idiom, re-tuned 254 (exact at 0 / 0.5 / 1):
const ORIGIN_SCALE: f32 = 254.0;
fn qo(buf: &mut Vec<u8>, v: f32) {
    buf.push((v.clamp(0.0, 1.0) * ORIGIN_SCALE).round() as u8);
}
// Reader:
fn qo(&mut self) -> Result<f32, WireError> {
    Ok(f32::from(self.u8()?) / ORIGIN_SCALE)
}
```

```rust
// read_object — replaces the current hardcoded-always [0.5, 0.0]:
let header = reader.u8()?;
let header2 = reader.u8()?;
// … sprite / s / lateral / elevation / scale / rotation / pitch / roll, unchanged …
let rotation_origin = if header2 & 0b1 != 0 {
    [reader.qo()?, reader.qo()?]
} else {
    [0.5, 0.0]
};
// NOTE: rotation_origin is reconstructed here, NOT range-checked — an out-of-[0,1] decoded value is
// caught downstream by validate_scenery's existing SceneryError::Origin (SCENERY_ORIGIN), the SAME
// path a JS-object-constructed Engine uses (contract.rs:818-828). Convergence, not duplication.
```

---

## References

| Topic | File / URL |
|-------|-----------|
| The gap this RFC closes (the deferred bump, the current skip-on-write) | `packages/wasm-engine/src/config_wire.rs:280-282` (`write_object`), `:962-969` (`read_object`) |
| `WIRE_VERSION` — currently 3, this RFC owns 3→4 | `packages/wasm-engine/src/config_wire.rs:63-75` |
| `SceneryObject` field order (frame-order-matches-struct-order precedent) | `packages/wasm-engine/src/contract.rs:164-201` |
| The existing origin O-check this RFC reuses (no new wire error) | `packages/wasm-engine/src/contract.rs:604`, `:818-828` (`SceneryError::Origin` / `SCENERY_ORIGIN`) |
| `divider_color`'s `u8`-fraction idiom (the grain this RFC re-tunes to 254) | `packages/wasm-engine/src/config_wire.rs:211-213` (write), `:854-856` (read) |
| The `fields`/E1–E5 precedent for decode-reconstructs / `from_parts`-validates | `packages/wasm-engine/src/config_wire.rs:846-869`, `:1183-1207`; `.claude/tasks/config-wire-fields.md` § Decision |
| Both constructors converging on `from_parts` | `packages/wasm-engine/src/engine.rs:337-374`, `:747-762` |
| The RFC that added the field (JS-object path) and deferred this wire half | `.claude/tasks/scenery-rotation-origin.md` § Non-goals, § Dependency & sequencing |
| The wire codec this amends (frame, grain philosophy, error-code table) | `.claude/tasks/engine-config-wire.md` § Decision, § Sub-tasks |
| The two prior wire-version-bump precedents (first-lands-owns-bump) | `.claude/tasks/engine-text-wire.md` (1→2); `.claude/tasks/config-wire-fields.md` (2→3, v1.2 addendum) |
| Footprint gate needs the real build, not a probe | `memory/feedback_measure_full_impl_not_probe_for_footprint.md` |
| WASM-seam errors = short stable codes, never a new one where an existing one converges | `memory/feedback_wasm_seam_error_codes.md` |
| Codec twin — pin edge cases (anchor-grid exactness, truncation, hostile bytes), not just the happy path | `memory/feedback_codec_twin_pin_edge_cases.md` |
| Bound every input in a magnitude claim (the metre-error derivation) | `memory/feedback_bound_all_inputs_in_a_magnitude_claim.md` |
