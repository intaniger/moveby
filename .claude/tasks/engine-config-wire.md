# Task: EngineConfig binary wire codec (`X2` quantized-varint) — studio export + engine decode

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_index.md (the board). Add a row there for this RFC. -->

## Summary

> Today the `EngineConfig` reaches the engine as a **live JS object** decoded field-by-field via
> `Reflect::get` (`decode.rs:599-621`, no serde) — there is no *wire* form, and if one is ever needed
> (a production `apps/resume` fetch, a shareable compact config file), the naive form is
> `JSON.stringify(config)` = **9,787 B** for a realistic scene (`Road Project (22)`). This RFC adds a
> **bespoke binary codec `X2`** — a TS **encoder twin** (studio) + a Rust **bytes decoder** (engine) —
> that carries the same config in **1,181 B raw (−88%)**, measured and round-trip-proven
> (`engineconfig-raw-wire-encoding-20260705.md`). The lever is **schema-positional layout** (drop the
> 51%-of-payload field-keys) + **per-property fixed-point varints** (the `polyline`/`elevation` codec
> idiom — delta→zigzag→varint — extended from geometry to scenery), sharing the `zigzag` primitive with
> `polyline.rs` verbatim. **Accepted tradeoffs:** (1) the codec is **lossy but bounded** — positions to
> cm, angles to 0.1°, time to 0.01 s (empirically lossless on authored ≤2-decimal data, and ~100× finer
> than the track's own 1.1 m wire grain); `scale` **stays `float32`** (its 0.00001→10 range defeats
> fixed-point). (2) It **coexists** with the JS-object path (additive, non-breaking — live preview
> unchanged), which means a **second decode path** whose WASM footprint must be **measured, not
> assumed** (`feedback_measure_full_impl_not_probe`). **Honest scope caveat — the win is conditional on two
> axes:** (i) it matters only for an **un-compressed** delivery (after brotli the edge narrows to −40%, §D);
> (ii) the −88% is a **scenery-showcase** figure — X2 carries `polyline`/`elevation` verbatim, so a
> **geometry-heavy** production route (~22 KB geometry, §B) sees far less (~−25%, § Expected Impact). So the
> honest v1 consumer is the **studio binary export/import**, *not* a production fetch. **v1 scope is
> sign-less configs** — a `text`/`font` config is fail-loud-rejected (`W4`), not silently dropped.

---

## Context

**What exists today.** The producer/consumer path (verified against current code + the two 2026-07-05
exploration passes):

```
studio author state ──roadProjectToEngineConfig()──► JS object ──new Engine(JsValue)──► Reflect::get decode ──► EngineConfig struct ──► from_parts
 (adapter.ts:27)         │ strips UUIDs/kind,          (adapter.ts:14)   (engine.rs:314)   (decode.rs:599-621,     (contract.rs:118)
                         │ expands `repeat`,                                                 hand-rolled, NO serde)
                         │ dedups worldW/H → sprites[]
```

- The engine constructor is `Engine::new(config: JsValue) -> Result<Engine, JsError>` (`engine.rs:314`);
  `EngineConfig::decode` walks the JS object with `js_sys::Reflect::get` per key (`decode.rs:599-621`) —
  serde-wasm-bindgen was **removed** to save ~30% release brotli (`engineconfig-decoder-sizing-20260621.md`).
- The **only** existing binary codec is the **polyline/elevation** channel: `decode()` +
  `decode_elevation()` in `polyline.rs`, sharing `read_varint` (`polyline.rs:17-29`) + `zigzag`
  (`polyline.rs:32-38`). **Crucial detail:** `read_varint` is a **5-bit-chunk-into-printable-ASCII**
  codec (`bytes[i] - 63`, mask `& 0x1f`, continuation `b < 32`) — designed to live inside a JSON
  **string**, *not* a raw-byte LEB128. The studio encoder twin is `encodeElevation` (`elevation.ts:9`),
  pinned cross-language by `encodeElevation([0,4.4,4.4,2.0]) === "?wA?n@"`.
- The config is **not fetched anywhere** — the studio builds it live as a JS object each keystroke
  (`Preview.tsx:122`); production `apps/resume` is unwired. "Over network" is a *hypothetical/future*
  path (§B of `engineconfig-decoder-sizing-20260621.md`).

**Why this is insufficient — the measured numbers** (`engineconfig-raw-wire-encoding-20260705.md`, the
real derived `EngineConfig` for `Road Project (22)`, **raw bytes, no brotli**):

| encoding | total B | vs JSON | new dependency |
|---|---|---|---|
| JSON minified (baseline) | 9,787 | — | none |
| MessagePack / CBOR (keys kept) | 7,822 / 8,283 | −20% / −15% | + library |
| Protobuf proto3 (float32) | 2,686 | −73% | + library (2.9–5.8 KB br, §A) |
| **X2 — bespoke quantized varint** | **1,181** | **−88%** | **none** |

The config is **89% scenery objects** (8,734 B); **51% of the object bytes are field-name keys** (4,429
of 8,734) — the single biggest lever, and one a schema-positional layout deletes outright. The novel
finding: the `animate`/`oscillate`/`shape` blocks compress **9.6–12×** (hardest of all — most
key/enum-redundant). MessagePack/CBOR are **dominated** (they keep keys; and they are *larger than JSON
after brotli*). Protobuf wins raw but adds a library **and** is beaten on size by bespoke.

ASCII — where the bytes go, and what each encoding keeps vs drops:

```
   JSON object (today)              X2 binary record (this RFC)
   ────────────────────            ────────────────────────────
   {"s":30,"lateral":-51,          [hdr][sprite u16][Δs varint][lateral varint]…
    "sprite":10,"scale":8,          ▲ keys GONE (schema-positional)   ▲ small ints = 1-2 B varint
    "animate":{"elevationM":        ▲ enum strings ("noWobble","time") → 2 bits
      {"from":-12,"config":{        ▲ defaults (pitch/roll=0) → absent via presence bitmask
       "responseDistance":10}}}}    ▲ scale = float32 (the ONE field fixed-point can't hold)
   ~224 B / object                  ~24.8 B / object   (9× smaller, round-trip-proven)
```

---

## Decision

Add a **bespoke binary `EngineConfig` wire codec `X2`**, additive and coexisting with the live
JS-object path:

1. **Wire form: a byte blob** (`Uint8Array`/`&[u8]`) — schema-positional (no field keys), per-property
   **fixed-point varints** (delta→zigzag→LEB128), a **1-byte presence bitmask** per object eliding
   defaults + optional blocks, and **1-byte/2-bit enums** for `driver`/`preset`/`waveform`/`shape.x`.
   `scale` (and scale-slot animation endpoints) stay **`float32`**. Grains: metre→cm (×100), degree→0.1°
   (×10), second→0.01 s (×100). The whole exact byte layout is §Sub-tasks (it is the *verified*
   scratchpad encoder — round-trips 966/966 bytes, 443 checks, 0 failures).
2. **Engine decoder (Rust):** a new construction entry `Engine::from_config_bytes(&[u8]) ->
   Result<Engine, JsError>` that decodes X2 → the **same** `EngineConfig` struct the JS-object path
   produces, then calls the **same** validation + `from_parts`. Only the field *extraction* is new
   (a byte cursor); everything downstream (O-table validation, sizing, `from_parts`) is **shared**.
   It **shares `zigzag` verbatim** with `polyline.rs` and adds a trivial **8-bit** LEB128 reader (the wire
   is bytes — OQ1 resolved; the polyline `read_varint` is 5-bit-ASCII, so the byte path gets its own reader).
3. **Studio export (P3-B, Tiger's fork, built 2026-07-05):** a single **wasm encode export**
   `#[wasm_bindgen] encode_config_bytes(JsValue) -> Uint8Array` = `EngineConfig::decode` (the SAME
   `decode.rs` path `new` uses) → `config_wire::encode` — **ONE Rust codec, both directions**, so there is
   **no TS encoder twin and no codec-twin drift** to guard (the hazard `feedback_codec_twin_pin_edge_cases`
   addresses is dissolved, not mitigated). *(The RFC originally drafted a TS `encodeConfigX2` twin — the
   `elevation.ts` ↔ `decode_elevation` tradition — but the P1 instrs-on-wire fold made a pure-TS encoder
   expensive for the expr opcodes; Tiger chose B over the A2 alternative, accepting that `encode` rides the
   SHARED bundle vs A2's lean-production twin.)* Studio `ExportPanel`: "Download `.bin`" + a `.bin` verify
   import (`Engine::from_config_bytes` → build = round-trip through the engine) — the concrete v1 consumer.
4. **Fail-loud at the boundary** (Core Principle 3 / PRINCIPLES §7 fail-loud-at-the-boundary, carried by
   Foundations §6's construction example `from_polyline -> Result`) — a truncated/oversized/undeclared-
   sprite blob throws `JsError` at construction with a **short stable code**, never an empty-as-success
   render (`feedback_wasm_seam_error_codes`), mirroring the existing O-table.

**Not chosen:** protobuf / MessagePack / CBOR — each adds a third-party runtime (against Core Principle
1) and each is **dominated** on raw size by X2 (protobuf) or **loses to JSON after brotli** (MsgPack/CBOR).

---

## Architecture / Design

### Expected Impact — honest and scene-dependent (the profile-gate number)

X2 carries `polyline`/`elevation` **verbatim** (correctly — already an optimal codec, §B of the 06-21
research) and shrinks only the **scenery/structured** portion (~9× on objects). So the total reduction is
**f(scenery : geometry ratio)**, *not* a fixed −88%:

- **`Road Project (22)`** (this RFC's sample) — a **scenery-showcase**: 9 GPS points (~59 B geometry) vs
  8,734 B scenery ⇒ the measured **−88%** (9,787 → 1,181 B).
- **A geometry-heavy production route** (§B of `engineconfig-decoder-sizing-20260621.md`: 8,878 polyline +
  4,439 elevation ≈ **22 KB** ASCII geometry) — X2 leaves that ~22 KB untouched and shrinks only the
  scenery layered on top, so the **total** reduction *structurally* collapses toward **~−25%** (estimate —
  the sample lacks both dense geometry *and* heavy scenery; not co-measured).

**The headline −88% is the showcase, not the universal.** This sharpens **OQ3**: the honest v1
justification is the **studio export** (compact, shareable, often scenery-heavy *authoring* configs), *not*
a production `apps/resume` fetch — whose deployed route is geometry-dominated, where X2's win is modest and
brotli narrows it further (§D). Stated here so the impact can't be read as a flat −88%
(`feedback_optimization_rfc_profile_gate`, `feedback_bound_all_inputs_in_a_magnitude_claim`).

### The two structural forks (both surfaced as Open Questions, with recommendations)

**Fork 1 — wire is BYTES vs an ASCII string (OQ1) — ✅ RESOLVED 2026-07-05 → BYTES** (Tiger). The table
is the record of the rejected alternative.

| | bytes (`Uint8Array`) — **recommended** | ASCII 5-bit string |
|---|---|---|
| size | **1,181 B** (the measured X2) | ~1.6× larger (5 data bits / byte) ≈ 1,900 B |
| codec reuse | shares `zigzag`; new 8-bit LEB reader (~10 lines) | **reuses `read_varint` verbatim** (5-bit) |
| delivery | `new Engine(Uint8Array)` / a `.bin` file / base64-in-JSON | fits a JSON string field like `polyline` |
| verdict | the measured win; a byte blob is the natural wire | reuse is elegant but pays 60% size — the thing we are minimizing |

**Decided (OQ1): bytes** — the measured 1,181 B, the honest wire for a fetch; the 8-bit reader is trivial
and `zigzag` is shared. (ASCII stays a documented fallback only if a JSON-string-only delivery is ever
mandated.)

**Fork 2 — decoder COEXISTS with vs REPLACES the JS-object decoder (OQ2) — ✅ RESOLVED 2026-07-05 →
COEXIST** (Tiger, v1). The table is the record of the deferred alternative.

| | coexist (additive) — **recommended v1** | replace (bytes-only) |
|---|---|---|
| live preview | unchanged (JS object, zero encode/decode per keystroke) | pays encode+decode every keystroke |
| decode paths | **two** (JS-object `Reflect::get` + bytes cursor) → footprint **up** | **one** (bytes) → smaller footprint |
| risk | additive, non-breaking, guarantee-preserving | rewrites the hot construction path the studio depends on |
| footprint | **must be measured** — the added path is new Rust (`feedback_measure_full_impl`) | measured net (removes the JS path) |

**Decided (OQ2): coexist** for v1 — additive, non-breaking, live preview untouched. The cost — a second
decode path — is exactly the footprint the **P2 gate must measure** (not "~0"; "reuses
`read_varint`/`zigzag`" is a *dependency* claim, not a footprint one). `replace` is revisited only if that
measured number is large relative to the wire savings.

### The codec is lossy-but-bounded — the correctness contract (derive before code — Core Principle 2)

Quantization is `q(v) = round(v · S) / S`. The error is **absolute and provably bounded**, independent
of input: `|v − q(v)| ≤ 0.5 / S = ½·grain`. Per category:

| category | fields | S | grain | max error |
|---|---|---|---|---|
| metre | `s`(Δ), `lateral`, `elevationM`, `worldSize`, positional anim endpoints, distance `at`, `responseDistance` | 100 | 1 cm | **5 mm** |
| degree | `rotation/pitch/rollDeg` + their anim endpoints/amplitudes | 10 | 0.1° | **0.05°** |
| second | `period`, `responseDuration`, time `at` | 100 | 0.01 s | **5 ms** |
| colour | lane `dividerColor` RGB (P1 fold — added grain) | 255 | 1/255 | **1/510** |
| **float32** | **`scale`** + scale-slot anim endpoints/amplitudes; `shape.t.range` | — | — | ~7 sig figs |

- **Empirically lossless on real data:** every authored value in `Road Project (22)` is ≤2 decimals and
  lands *exactly* on the grid (round-trip worst Δ = 1.4e-14, float noise). The 5 mm/0.05°/5 ms bound only
  bites on finer-authored input — and it is **~100× finer than the track's own wire** (`polyline` 1.1 m,
  `elevation` decimetre; `polyline.rs:66,87`), so a scenery object is quantized far finer than the road
  it sits on.
- **`scale` is the one field fixed-point cannot hold** — 9 objects are sky-drop sentinels
  (`scale ∈ {0.00001…0.001}`, a studio idiom to hide an object until a `from:0` animation grows it), a
  6-order-of-magnitude range. An absolute cm grid maps `0.00001 → round(0.001) = 0`, which both destroys
  the value **and** violates contract O5 (`scale > 0`). So `scale` stays `float32` — 30% of the quantized
  base. (A cleaner data model — an explicit `hiddenUntil` flag — would let it quantize; **Non-goal**.)
- **`period > 0` survives quantization** (contract O9's divide-guard) — `period` is `second`-grain
  (×100), so any authored `period ≥ 0.01 s` stays positive; the decoder re-validates O9 regardless.

### The codec-twin discipline (the §8 test seam)

The TS `encodeConfigX2` and the Rust `from_config_bytes` are a **codec twin** — they must agree
byte-for-byte or the config silently corrupts, the exact failure class `decode_elevation` ↔
`encodeElevation` guard against. So (P1/P3):
- a **cross-language fixture** — `encodeConfigX2(sampleConfig)` equals a checked-in byte vector, and
  `from_config_bytes(thatVector)` round-trips to the sample within grain (the `"?wA?n@"` idiom, at
  config scale);
- **edge fixtures, not just the happy path** (`feedback_codec_twin_pin_edge_cases`): a **truncated**
  blob (mid-varint, mid-object), an **empty** scenery, an object with **every** optional block present,
  an object with **none**, a repeat-expanded run, the `shape` `expr` string, a sky-drop `scale` sentinel.

### Fail-loud — the O-table extends to bytes

The JS-object decoder is fail-loud with a stable-code O-table (`decode.rs` / `contract.rs` `SceneryError`
+ `SCENERY_*` codes). `from_config_bytes` reuses the **same** validation (it produces the same struct),
and adds **wire-level** codes for byte faults the JS path can't have:

| code | seam code (`WireError::code()`) | condition |
|---|---|---|
| `W1` | `WIRE_TRUNCATED` | truncated OR **over-length** varint (`read_uvarint` caps at 5 bytes), a length/count running past the buffer (bound-before-alloc), or **invalid UTF-8** in a string |
| `W2` | `WIRE_TRAILING` | trailing garbage (bytes remain after the whole config decoded) |
| `W3` | `WIRE_VERSION` | unknown leading `version u8` (OQ5 — adopted) |
| `W4` | `WIRE_UNSUPPORTED` | ~~the config carries `text`/`font` (out of v1 scope)~~ **STALE as of `engine-text-wire` (v2, implemented) — the wire now carries `text`; see that RFC for the current frame + error table.** |
| `W5` | `WIRE_UNSUPPORTED` | ~~**(P1 fold)** a **non-empty `fields`** (Preview-only)~~ **STALE as of `config-wire-fields` (implemented) — the wire now carries ATLAS-CELL `fields`; `W5` narrowed to mean a FILE-mode span present (`sprite: None`). See `config-wire-fields.md` for the current frame + error table.** |
| `W6` | `WIRE_PROGRAM` | **(P1 fold, expr-on-wire)** a shape program's instr stream is malformed / oversized / **stack-invalid** — caught by `expr::validate_program` before it can underflow-panic `eval_expr` per frame |

The `read_varint` truncation-returns-`None` idiom (`polyline.rs:21`) is the model — surface it as a
`Result`, never index past the buffer. (Unlike the polyline strings, a fetched blob **could** be
untrusted, so this is adversarial hardening, not just baked-constant hygiene — a threat-model note the
plan must state, `feedback_build_time_input_not_untrusted`.)

### Why NOT the alternatives (the reference-attachment obligation)

- **protobuf / MessagePack / CBOR** — rejected: each is a third-party runtime (Core Principle 1) and each
  is dominated on the measured axis (§B table above). This is *consistent* with, not contradicted by, the
  `encoded-elevation-encoding-survey-20260608.md` finding ("KEEP the decimetre→delta→zigzag→varint codec;
  reject LEB128/FastPFor/general compressors") — that survey was about **geometry deltas near entropy**,
  where the codec choice is moot after brotli; X2's win is a **different lever** (dropping keys on
  key-heavy structured data), which brotli only *partially* recovers (§D: −40% survives).
- **re-encoding the `polyline`/`elevation` channels** — **Non-goal**: they are already an optimized codec
  (59 B for this route) and §B of the 06-21 research showed binary vs their ASCII form is ±0 after brotli.
  X2 carries them **as-is** (as embedded length-prefixed strings).

---

## Implementation Plan

K = 3. The phases isolate the **pure codec** (P1, native `cargo test`, no WASM/studio — the §1
test-behind-a-seam) from the **engine wiring + footprint measurement** (P2) and the **studio twin +
export** (P3). Mirrors the `elevation.ts` ↔ `decode_elevation` twin's own build order.

### Phase 1 — The pure codec behind a seam (Rust encoder + decoder, native round-trip)

1. New module `config_wire.rs` (`decode` sector): a **pure** `encode(&EngineConfig) -> Vec<u8>` +
   `decode(&[u8]) -> Result<EngineConfig, WireError>`, the exact byte layout in §Sub-tasks. Share
   `zigzag` with `polyline.rs` (hoist to `vec.rs` or a shared `varint` mod); add an 8-bit `read_uvarint`
   / `write_uvarint`. Quantize per the grain table; `scale` as `f32` LE.
2. Keep it **native-testable** — `encode`/`decode` take a plain `EngineConfig`, no `JsValue`, so the risky
   codec math is behind a pure seam the suite covers (Core Principle 1, §1).
3. **Test gate (objective):** `cargo test` green with — (a) **round-trip** `decode(encode(cfg)) == cfg`
   within grain for a hand-built config exercising every v1 field type (base scalars, all 3 anim/osc/shape
   blocks, **both animation forms — legacy `from/to` AND a keyframe chain of `n≤8`**, a sky-drop `scale`, a
   `shape.expr`); (b) **byte-exactness** — `encode(sample)` equals a checked-in `&[u8]` fixture (the twin
   anchor); (c) **truncation** — `decode` of every prefix of a valid blob returns `Err(W1)`, never
   panics/over-reads (the `read_varint`-None discipline); (d) **grain bound** — a property test asserts
   `|v − q(v)| ≤ ½·grain` per category; (e) **text reject** — `encode` of a config carrying `text` returns
   `Err(W4)` (out-of-scope refused, not silently dropped). Plus `clippy` clean.
4. **Comprehension gate (subjective):** AI asks one unpredictable ≤3-line question.

### Phase 2 — Engine bytes constructor + the footprint measurement (coexists with the JS path)

1. Add `#[wasm_bindgen] Engine::from_config_bytes(bytes: &[u8]) -> Result<Engine, JsError>` (`caller`):
   `config_wire::decode` → the **same** validation + `from_parts` the JS path uses (share everything
   downstream of field extraction). Map `WireError` → stable `W*`/existing `SCENERY_*` codes
   (`feedback_wasm_seam_error_codes`). The JS-object `new Engine(JsValue)` is **untouched** (guarantee:
   absent bytes ⇒ today's path byte-identical).
2. **Measure the added WASM footprint on the REAL build** (`feedback_measure_full_impl_not_probe`): build
   release `.wasm` before/after P2, report raw + brotli delta. This is the honest cost of the second
   decode path — the number the "coexist" decision rides on. If it exceeds the wire savings on a realistic
   config, that re-opens OQ2 (replace, not coexist).
   > **✅ MEASURED 2026-07-05** (ship build — nightly `-Cpanic=immediate-abort`, brotli is the shipped
   > metric). P1's `config_wire` dead-code-eliminates until a `#[wasm_bindgen]` export reaches it, so the
   > delta IS purely the coexisting second decode path: **163,351 → 175,267 B raw (+11,916, +7.3 %)** ·
   > **62,876 → 67,580 B brotli (+4,704, +7.5 %)**. A one-time BUNDLE cost (downloaded once, cached),
   > modest against the per-config wire saving (~8.6 KB/config on the showcase). Does **not** re-open OQ2
   > `replace`: the JS-object path is needed for the live-preview keystroke loop regardless, so it can't be
   > removed to reclaim the delta.
   > **⚠ RE-MEASURED post-P3** (the number above is decode-ONLY — P2 measured it before `encode_config_bytes`
   > existed). Option B (P3) adds `encode` to the SHARED bundle, and `encode` uses *different* functions than
   > `decode` (writers / `zigzag_encode` / the sort / quantizers) — so "encode ≈ decode" was an assumption, not
   > a measurement (`feedback_measure_full_impl_not_probe`). Ship build with BOTH live: **191,875 raw /
   > 70,999 br** ⇒ full X2 delta **+28,524 raw (+17.5 %) / +8,123 br (+12.9 %)** — `encode`'s marginal add over
   > decode is **+16,608 raw / +3,419 br** (larger raw, better-compressing). `apps/resume` (decode-only) carries
   > that +3,419 br unused: the Core Principle 1 cost B trades away, accepted by Tiger.
3. **Test gate (objective):** `wasm-pack test` green — `from_config_bytes(encodeFixture)` builds an engine
   whose `scenery_buffer()` (seek to a fixed `s`) is **byte-identical** to the same config built via the
   JS-object path (the two constructors converge); a truncated blob throws the `W1` code. Plus the
   footprint delta is **recorded** (not gated on a target — measured + reported, per the profile-gate
   discipline). `cargo test` + `clippy` clean; GL-spy bun suite unchanged (no renderer/shader edit).
4. **Comprehension gate (subjective):** one ≤3-line question.

### Phase 3 — Studio binary export/import (the v1 consumer) — **built as OPTION B (wasm encode export)**

*(Tiger's fork chose B over the drafted A2 TS twin — see Decision item 3. So there is NO `config-wire.ts`
TS encoder and NO cross-language fixture; the "twin" collapses to one Rust codec reached both directions.)*

1. Rust `#[wasm_bindgen] encode_config_bytes(JsValue) -> Uint8Array` (`config_wire.rs`) = `EngineConfig::decode`
   → `config_wire::encode`. Studio `ExportPanel.tsx`: "Download `.bin`" (raw, OQ6) + a `.bin` **verify**
   import (`Engine::from_config_bytes` → build; a `.bin` is the lossy engine config, so it round-trips
   *through the engine* — it does not rebuild the editable RoadProject). `errors.ts` maps the `WIRE_*` codes.
2. **Correctness by construction, not a hand-synced fixture:** one codec both directions ⇒ P1's
   `decode(encode(cfg)) == cfg` already proves the inverse; the wasm gate adds the end-to-end check.
3. **Test gate (objective):** `wasm-pack test` green — (a) `encode_config_bytes(jsObject)` → `from_config_bytes`
   builds an engine **byte-identical** to `Engine::new(jsObject)` (drive both, compare `vertex_buffer` +
   `scenery_buffer`); (b) a `text`/`fields` config throws `WIRE_UNSUPPORTED` across the seam; (c) a truncated
   blob throws `WIRE_TRUNCATED`. Studio `tsc --noEmit` 0 · changeset `eslint`-clean · `next build` ✓ · `bun
   test` green (renderer untouched).
4. **Comprehension gate (subjective):** one ≤3-line question.

> One-phase-one-MVP: P1 alone is a shippable, fully-tested pure codec (no engine/studio change); P2 makes
> the engine *decode* it (with the footprint cost on the table); P3 makes RoadForge *emit* it.

### Ship obligations (post-`approved`, before commit/merge) — **update `ENGINE_FOUNDATIONS.md`**

`approved` is terminal; **Ship is post-terminal** (CLAUDE.md § SDLC). Per the project's Ship discipline
(depth-test's ship rewrote `ENGINE_FOUNDATIONS.md §9` + its RFC hook; hills' ship rewrote §3/§9), landing
this codec **must** update Foundations so it no longer describes a single JS-object decoder — a stale
Foundations is the exact failure the discipline exists to prevent. Concretely:

1. **Resources & references** (the resource index) — add `engineconfig-raw-wire-encoding-20260705.md` (the
   measurements) **and** this RFC as a **landed** capability, beside the existing
   `encoded-elevation-encoding-survey-20260608.md` / `engineconfig-decoder-sizing-20260621.md` entries.
2. **The seam / decode fact** — Foundations today has **no card owning "config decode"** (the closest are
   §6's construction fail-loud example and the §3 `decode`-hook, which own *polyline* decode). This ship
   adds a note to §6/§3 (or a small new sub-card) recording that engine construction now has **two**
   decoders producing the **same** `EngineConfig` struct + validation — the live JS-object `Reflect::get`
   path (`decode.rs`) and the X2 bytes path (`config_wire.rs` / `from_config_bytes`) — and that the
   `zigzag`/varint idiom is now **shared** across `polyline.rs` and the config codec.
3. **The RFC hook** — amend the owning card's hook so a **future** config-wire RFC must declare: (a) which
   decode path it changes (the coexist invariant — both converge on the same struct), (b) the **codec-twin**
   byte-exactness + a cross-language fixture, (c) the **measured** decoder-footprint obligation (never
   "~0"), (d) the lossy-bounded grain contract (`scale` stays `f32`).
4. **Contract** — if a standalone `engine-config-wire.v1.md` contract is adopted (T3 sub-choice), land it
   beside the existing `engine-*.v1.md` contracts; else the §Sub-tasks layout is the reference and the
   Foundations note points to it.

This ship step is **part of this RFC** (its own board Ship task), not optional — T9 `approved` does not
close the work until Foundations reflects the landed codec.

---

## Requirements

### Functional

- [ ] A pure Rust `encode`/`decode` codec round-trips an `EngineConfig` **within v1 scope** (geometry +
      lanes + scenery, incl. **keyframe-chain** animations) within the stated grains.
- [ ] A config carrying `text`/`font` is **fail-loud-rejected** (`W4`) at encode, **never silently
      dropped** — the caller falls back to the JS-object path (v1 = sign-less configs).
- [ ] `Engine::from_config_bytes(&[u8])` builds an engine byte-identical to the JS-object path for the same config.
- [ ] The studio `encodeConfigX2` is byte-exact with the Rust decoder (cross-language fixture pinned).
- [ ] The studio can **export** a config as X2 bytes and **import** them back (round-trip through the engine).
- [ ] `scale` (and scale-slot animation endpoints) are carried as `float32`; all other scalars quantized.
- [ ] A truncated / trailing-garbage / undeclared-sprite blob throws a stable-coded `JsError` at construction.
- [ ] Absent bytes ⇒ the JS-object path is byte-identical to today (additive, non-breaking).

### Non-functional

- [ ] **Bounded loss** — `|v − q(v)| ≤ ½·grain` per category, property-tested; empirically 0 on authored data.
- [ ] **Footprint measured** — the added decoder's real-build WASM delta (raw + brotli) is reported (not assumed).
- [ ] **Zero third-party dependency** — no protobuf/msgpack/cbor runtime, engine or studio (Core Principle 1).
- [ ] **Determinism** — `encode` is a pure function of the config (byte-stable); the twin fixture proves it.
- [ ] **No renderer/GLSL/shader change** — construction-time only; the per-frame seam is untouched.
- [ ] **Foundations updated on ship** — landing the codec records it in `ENGINE_FOUNDATIONS.md` (the
      resource index + the §6/§3-hook two-decoders fact + the RFC hook), never leaving Foundations
      describing a single JS-object decoder (see § Ship obligations).

---

## Non-goals

- **Replacing the JS-object live-preview path** — v1 coexists (OQ2); a bytes-only engine is deferred.
- **Re-encoding `polyline`/`elevation`** — already an optimized codec; carried as-is (§B: binary vs ASCII ≈ 0 after brotli).
- **`text` / `font` (`TextConfig`) encoding** — v1 covers **sign-less** configs (geometry + lanes +
  scenery). The font glyph table is a larger, *separate* sub-codec — where binary wins biggest (§D of the
  06-21 research) **but** it is a shared, cached, downloaded-once asset that arguably should not ride the
  per-config wire. A `text`-carrying config is **fail-loud-rejected** (`W4`, → JS-object fallback), not
  silently dropped. A v2 `engine-text` wire codec is the follow-up.
- **A `hiddenUntil` flag to let `scale` quantize** — a data-model change that would recover `scale`'s 30% of the base; a separate studio/contract RFC.
- **Compression (brotli/gzip) of the blob** — orthogonal; if the delivery brotlis, the raw win narrows to −40% (§D) — that's a delivery decision, not this codec's.
- **The compact `repeat` descriptor** — orthogonal and *composable*, not encoded in v1's frame. Today the
  adapter expands `repeat` client-side, so X2 encodes only the **flat `objects` list**. If
  `scenery-repeat-primitive` lands, the X2 frame gains a **`repeats` section** (a `SceneryRepeat` record =
  the object encoding **plus** `interval` qm + `count` uv) beside `objects` — the two levers compose
  (`scenery-repeat-primitive` shrinks *record count*; X2 shrinks *bytes per record*; research §F). v1 does
  **not** add that section; it is a one-line frame extension when that RFC lands (noted in the Ship hook).
- **A production `apps/resume` fetch pipeline** — this RFC provides the codec + the studio consumer; wiring a production fetch is a separate `caller`/infra RFC (and is the profile-gate trigger, below).
- **A "sorted wire → faster engine init" optimization** — **profiled and rejected as a non-lever**
  (`.claude/research/engine-init-profile-20260720.md`). The X2 encoder already sorts objects before the
  Δ-`s` pass; the decoder's downstream `from_parts` re-sort (`validate_scenery`, `contract.rs:806`) is
  **shared** with the JS-object path and, being Rust's adaptive stable `sort_by`, runs on already-sorted
  input in O(N) — **sub-microsecond** for a realistic object count. The one init profile captured (`Trace-20260720T162711`) is a **studio
  live-preview reconstruction on the JS-object `Reflect::get` path** — **~89 % idle**, the entire engine WASM
  footprint **~44 ms inclusive (≈ 11 ms un-throttled)**, the wire codec **not on that path at all** (OQ2 keeps
  the live-preview JS-object path unchanged). The sort is not measurable in init. A sorted-wire *invariant* is
  defensible only on **non-init** grounds (determinism / one-fewer-pass / decode cleanliness) — it is **not**
  an init-time lever, and must not be re-proposed as one.

---

## Open Questions

**OQ1–OQ5 resolved 2026-07-05 (Tiger); OQ6 (a minor P3 delivery detail) is the only one open.** Decisions
folded present-tense into the Decision / Architecture above.

- **OQ1 — bytes vs ASCII wire? → ✅ BYTES.** Raw byte blob = the measured 1,181 B; shares `zigzag`, adds a
  trivial 8-bit LEB reader. (ASCII-5bit rejected: +60% size.)
- **OQ2 — coexist vs replace the JS-object path? → ✅ COEXIST (v1).** Additive, live preview untouched; the
  second decode path's footprint is P2's measured number (revisit `replace` only if that number is large).
- **OQ3 — build now vs park until a production fetch? → ✅ NOW.** Grounded on the studio `.bin`
  export/import consumer (P3); the production-fetch win stays conditional / un-brotli'd (§ Expected Impact).
- **OQ4 — grain values? → ✅ cm / 0.1° / 0.01 s** (per recommendation) — empirically lossless on authored
  data, ~100× finer than the track wire; `scale` stays `f32`.
- **OQ5 — version/magic prefix byte? → ✅ YES** — one leading `version u8`, `W3` on mismatch (forward-compat).
- **OQ6 — studio export as raw `.bin` vs base64-in-JSON? → ✅ RAW `.bin`** — no +33% base64 inflation;
  base64 only if a JSON envelope is ever required.

**`OQ = ∅` ✅ — all six resolved 2026-07-05 (Tiger).** The only remaining gate to `accepted` is Tiger's
explicit **`approve`**: that fires **T3 → `accepted`**, after which **T4** permits implementation (P1). The
RFC stays **`proposed`** until that explicit approve — answering the OQs is not itself the approve.

---

## Constraints

- **Additive, non-breaking baseline** (Core Principle 13) — absent X2 bytes ⇒ the JS-object path is
  byte-identical to today; the two constructors must **converge** on the same `EngineConfig` struct.
- **Codec twin, byte-exact** (`feedback_codec_twin_pin_edge_cases`) — the TS encoder and Rust decoder are
  pinned by a cross-language fixture **and edge fixtures** (truncation, empty, all-blocks, none, sky-drop
  scale), not just the happy round-trip. A drift silently corrupts the config.
- **Fail-loud at the boundary** (Core Principle 3 / PRINCIPLES §7, via Foundations §6's construction
  fail-loud example; `feedback_wasm_seam_error_codes`) — a
  truncated/oversized/undeclared blob ⇒ `JsError` with a short **stable code** (`W*`/`SCENERY_*`), never an
  empty-as-success render; the `read_varint`→`None` truncation idiom is the model. A fetched blob is
  **untrusted** input (unlike the baked polyline strings) — adversarial hardening, threat-model stated.
- **Footprint is MEASURED, not assumed** (`feedback_measure_full_impl_not_probe`) — the added decoder's
  real-build WASM delta is reported; "reuses `read_varint`/`zigzag`" is a *dependency* claim (true), not a
  *footprint* claim (unmeasured until P2 builds it).
- **Bounded, documented loss** (Core Principle 2) — the grain → max-error contract is stated and
  property-tested; `scale` stays `float32` by necessity (the sentinel range), `period > 0` survives (O9).
- **Zero third-party dependency** (Core Principle 1) — no protobuf/msgpack/cbor, engine or studio; the win
  is *why* bespoke beats them (dominated on size, and they add a runtime).
- **Determinism by construction** (§11 / Core Principle 13) — `encode` is a pure function of the config
  (stable byte order — objects sorted by `s` before Δ-varint, matching the engine's own construction sort).
- **No renderer / GLSL / shader touch** — construction-time codec only; the per-frame seam
  (`fill_scenery_and_view`, the zero-copy path) is unchanged.
- **Ship updates Foundations** (project Ship discipline — `approved` terminal, Ship post-terminal) — the
  landed codec is recorded in `ENGINE_FOUNDATIONS.md` (resource index + the two-decoders seam/decode fact +
  the RFC hook) as its own board Ship task; a Foundations still describing one JS-object decoder is stale
  (§ Ship obligations; the depth-test / hills ship precedent).

---

## Sub-tasks

**The exact wire layout** (this is the *verified* scratchpad encoder — round-trips 966/966 object bytes,
443 checks, 0 failures; `scratchpad/{measure,verify}.mjs` from the 2026-07-05 experiment). Primitives:
`uv` = 8-bit LEB128 unsigned; `sv` = zigzag(`v`) then `uv` (shares `polyline.rs::zigzag`); `qm(v) =
sv(round(v·100))`; `qd(v) = sv(round(v·10))`; `qs(v) = sv(round(v·100))`; `f32` = 4 bytes LE; `str` =
`uv(len)` + UTF-8 bytes.

> **Frame diagram below is the v1 snapshot — three RFCs extended/will extend it since, in shipped order:**
> `engine-text-wire` (v2, implemented) inserted a `text` section and lifted `W4`; `config-wire-fields`
> (implemented; v1.2 addendum committed `ca214c7`) inserted a `fields` section (between `scenery` and
> `text`) and, in its v1.2 addendum, bumped to **v3** for a `fields_atlas` section. **`config-wire-rotation-
> origin` (proposed) will widen the per-object header 1→2 bytes (v3→v4) to finally carry
> `SceneryObject.rotation_origin`** — today's frame deliberately drops it on write / defaults it on read
> (`write_object` `config_wire.rs:280-282`, `read_object` `:962-969`), a documented gap
> `scenery-rotation-origin.md` left open pending this row's call. None of the three is folded into the
> diagram below — read `config_wire.rs`'s module doc, or each RFC's § Decision section, for the current
> byte-exact frame order.

```
Frame:                                            # (as BUILT in config_wire.rs — P1 folds inline)
  version   : u8                                   # OQ5; decode rejects a mismatch → W3
  polyline  : str        # the existing polyline5 ASCII, carried verbatim
  elevation : str        # elevation ASCII verbatim; "" ⇔ absent (None)
  laneSpans : uv count, then per span:
                start qm, end qm, laneCount uv, dividerPattern u8,
                r u8, g u8, b u8    (dividerColor ×255),  dashOn qm, dashGap qm
  scenery   : u8 present (0 ⇒ None; else — the Option<SceneryConfig> presence, P1 fold:)
                atlas   : cols uv, rows uv, pxWidth uv, pxHeight uv
                sprites : uv count, per sprite: sprite u16, worldSize0 qm, worldSize1 qm, cellSpan0 uv, cellSpan1 uv
                objects : uv count, then per object (SORTED by s, total_cmp), each:

Object:
  header u8 = bit0 hasAnimate | bit1 hasOscillate | bit2 hasShape
            | bit3 elevationM≠0 | bit4 scale≠1 | bit5 rot≠0 | bit6 pitch≠0 | bit7 roll≠0
  sprite u16
  s        : qm(s − prevS)          # delta from previous (sorted) — small varint
  lateral  : qm
  elevationM : qm      if bit3
  scale    : f32       if bit4      # the ONE non-quantized scalar
  rotationDeg : qd     if bit5;  pitchDeg : qd if bit6;  rollDeg : qd if bit7
  if hasAnimate  : Animate
  if hasOscillate: Oscillate
  if hasShape    : Shape

Animate:   slotmask u8 (7 bits: rot,pitch,roll,scale,lateral,elev,s = PropKind::ALL), then per set slot:
  PropAnim: flags u8 = bit0 driver | bits1-2 preset | bit3 isMulti(n>1)     # (P1 fold: uniform CHAIN form —
                     | bit4 hasRespDist(≠15) | bit5 hasRespDur(≠1.0)        #  the Rust struct is ALWAYS a chain,
            from  (grain by SLOT: metre|degree|f32-for-scale)               #  legacy {from,to,at} already
            if isMulti:  n uv, then n × { at, value }   # n ≤ KEYFRAMES_MAX  #  desugared → n=1; so no legacy
            else (n=1):  { at, value }                  # count byte skipped #  wire branch to reconstruct)
            responseDistance qm if hasRespDist ; responseDuration qs if hasRespDur
              # at = qm|qs by driver; value = grain by SLOT. Default preset/driver ALWAYS carried (concrete
              # in the struct); responses elided when == the (15, 1.0) decode.rs defaults.

Oscillate: slotmask u8 (6 bits: rot,pitch,roll,scale,lateral,elev = PropKind::ALL[..6]), then per set slot:
            flags u8 = bit0 waveform | bit1 hasPhase(≠0)
            amplitude (grain by SLOT),  period qs,  phase qs if hasPhase

Shape:     flags u8 = bit0 hasT | bit1 s-binding | bit2 lateral-binding | bit3 elev-binding
           if hasT: u8 (bit0 driver | bit1 loop), range0 f32, range1 f32, over qm, at qm
           per binding: x u8 (0=t,1=position), then the COMPILED program (P1 fold — NOT source str;
             ShapeBinding holds no source, expr.rs "the string never lives in the engine"):
               spelling u8 (0 none | 1 x | 2 t | 3 s), instrCount uv, then per instr: opcode u8 [+ f32 if Push]
             depth is RE-DERIVED + RE-PROVEN stack-safe at decode (expr::validate_program) → W6 on a bad stream
```

**Wire coverage & v1 scope** (the spec must cover the *whole* `EngineConfig`, not just the sample — a
silently-unrepresentable field is a latent "can't encode this config" defect). The verified 966-byte
round-trip covered `Road Project (22)` — **all-`from/to` animations, sign-less**. Reconciling against the
full schema (`contract.rs:118` + sub-structs):
- **Keyframe-chain animations** — `PropertyAnimation` is EITHER legacy `{from,to,at}` OR a keyframe chain
  `{from, keyframes:[{at,value}], n}` (`contract.rs:249-274`, `KEYFRAMES_MAX=8`). Both are in the layout
  above (`isKeyframeForm`), but the chain form is **unmeasured** — **P1 must round-trip it** (the sample
  had none).
- **`fields`** — **STALE**: this was true at v1. `config-wire-fields` (implemented) put ATLAS-CELL
  `fields` on the wire (a new section between `scenery` and `text`); a FILE-mode span (`sprite: None`)
  still refuses the whole list (`W5`, narrowed meaning — see the error table above). Current frame +
  byte layout: `config-wire-fields.md` § Decision.
- **`text` / `font` (`TextConfig`)** — a **v1 Non-goal** (a separate, larger sub-codec; see Non-goals). A
  config carrying `text` is **fail-loud-rejected** (`W4`), **never silently dropped** — the caller falls
  back to the JS-object path. The font glyph table is where binary wins *biggest* (§D of the 06-21
  research: 25 KB BMFont → 599 B bespoke-int) **and** it is a **shared, cached, downloaded-once** asset,
  so it arguably should not ride the per-config wire at all — a v2 `engine-text` codec call, not this one's.

**Grain-by-slot** (the per-property rule the advisor flagged): an `animate`/`oscillate` endpoint or
amplitude takes its **target slot's** category — `elevationM`/`lateral`/`s` → metre, `rotation/pitch/roll`
→ degree, `scale` → **f32**. `at`/`responseDistance` follow the **driver** (distance→metre, time→second).

**Shared primitive hoist** (P1): `zigzag` currently lives in `polyline.rs:32`; hoist it (and a new 8-bit
`read_uvarint`/`write_uvarint`) to a shared `varint` module so both the polyline codec and `config_wire`
use one copy (`feedback_dry_worth_scales_with_site_count` — now 2 sites).

---

## References

| Topic | File / URL |
|-------|-----------|
| The measurements (X2 = 1,181 B / −88%; the decomposition; the brotli caveat) | `.claude/research/engineconfig-raw-wire-encoding-20260705.md` |
| Prior sizing (decoder footprint is the dominant lever; serde removed) | `.claude/research/engineconfig-decoder-sizing-20260621.md` §A/§B/§E |
| Foundations — the WASM↔WebGL seam; fail-loud-across-seam (`from_polyline -> Result`); construction upstream of it | `ENGINE_FOUNDATIONS.md` §6 (+ PRINCIPLES §7 fail-loud) |
| Foundations — the `decode` sector + the varint codec idiom (delta→zigzag→varint) | `ENGINE_FOUNDATIONS.md` §3 hook; `.claude/research/encoded-elevation-encoding-survey-20260608.md` |
| The primitives to share (`read_varint` 5-bit ASCII, `zigzag`) | `packages/wasm-engine/src/polyline.rs:17-38` |
| The current JS-object decoder (the path X2 coexists with) | `packages/wasm-engine/src/decode.rs:599-621`; `engine.rs:314` |
| The `EngineConfig` struct (what both paths produce) | `packages/wasm-engine/src/contract.rs:118` + sub-structs |
| The codec-twin precedent (studio encode ↔ Rust decode, cross-language fixture) | `apps/studio/lib/elevation.ts:9` ↔ `polyline.rs:77` (`"?wA?n@"`) |
| Studio producer + export/import surface | `apps/studio/lib/adapter.ts:27`; `components/ExportPanel.tsx`; `components/ImportPanel.tsx` |
| Codec twin — pin edge cases, not just happy path | `memory/feedback_codec_twin_pin_edge_cases.md` |
| Footprint gate needs the real build, not a probe | `memory/feedback_measure_full_impl_not_probe_for_footprint.md` |
| Optimization RFC needs a falsifiable gate / measured cost | `memory/feedback_optimization_rfc_profile_gate.md` |
| WASM-seam errors = short stable codes, never console | `memory/feedback_wasm_seam_error_codes.md` |
| Build-time vs untrusted input (a fetched blob IS untrusted) | `memory/feedback_build_time_input_not_untrusted.md` |
| The complementary compact-repeat primitive (orthogonal lever) | `.claude/tasks/scenery-repeat-primitive.md` |
| The init profile — why "sorted-wire for faster init" is a non-lever (studio JS-object path, ~89% idle, sort is µs) | `.claude/research/engine-init-profile-20260720.md` |
