# EngineConfig — RAW wire-size encoding experiment (2026-07-05)

Measured on the real `EngineConfig` **derived** from `Road Project (22).json` (studio adapter
`roadProjectToEngineConfig`, run live via bun — not a hand-replica). Axis: **raw bytes on the wire,
no brotli / no gzip** (Tiger's explicit ask). This is the complement to
`engineconfig-decoder-sizing-20260621.md`, which measured the *decoder footprint* (the lever it found
dominant) and the *brotli'd* geometry wire (where binary's edge evaporates). Here we ask a different
question: **how small can the config get on the wire uncompressed, and does that win survive brotli?**

> **Framing (applicability).** The config is **not fetched today** — the studio builds it live as a JS
> object; production `apps/resume` is unwired (per §B of the 06-21 doc). "Over network" is therefore a
> *hypothetical future fetch*. Raw size is the deciding axis **only** when that fetch is un-compressed —
> an inline `<script>`/WASM embed, a CDN/host without brotli, or a decode-latency-bound path. If the
> fetch is brotli'd, see §D (the win narrows but, unlike geometry, does **not** vanish).

All encoders are real (each emits a `Buffer`; size = `.length`). Scripts:
`scratchpad/{gen_config,measure,verify}.mjs`. Protobuf cross-checks §E (22.0 vs ~21.5 B/obj base);
the quantized codec is proven by a full round-trip (§E).

---

## A) What is actually measured — the derived `EngineConfig`

The adapter already strips the studio authoring cruft, so the honest baseline is **much smaller than
the 12.7 KB project JSON**: no UUIDs (−1.3 KB), no `kind:"sprite"`, `repeat` pre-expanded client-side,
and `worldW/H` deduped into a `sprites[]` table. The real wire object:

| part | minified JSON B | note |
|---|---|---|
| **total** | **9,787** | the baseline (J0) — what a naive `JSON.stringify(config)` POST costs today |
| `scenery.objects[]` (39) | **8,734 (89%)** | base scalars 4,055 · `animate` 3,490 · `oscillate` 1,031 · `shape` 155 |
| `scenery.sprites[]` (23) | 759 | deduped `{sprite, worldSize}` table |
| `laneSpans` (1) / `atlas` | 103 / 50 | |
| `polyline` / `elevation` | 47 / 12 | **negligible — only 9 GPS points** (a scenery-showcase route) |

Because the geometry is 59 B, **this project isolates the scenery/animation encoding** — the part the
06-21 doc never decomposed. Of the 8,734 object bytes, **4,429 (51%) are field-name keys** — the single
biggest raw lever, and the one a schema-positional layout deletes entirely.

---

## B) RAW wire size — the headline table (no brotli, no gzip)

| # | encoding | total B | objs[] B | vs J0 | precision | new dependency |
|---|---|---|---|---|---|---|
| **J0** | JSON minified (today's wire) | **9,787** | 8,734 | — | exact decimal | none (`JSON.parse` native) |
| J1 | JSON + **default-elision** | 8,162 | 7,132 | **−17%** | exact decimal | **none** — same JS-object decoder |
| M | MessagePack (keys kept) | 7,822 | 6,985 | −20% | f64 exact | + library |
| C | CBOR (keys kept) | 8,283 | 7,382 | −15% | f64 exact | + library |
| P | **Protobuf** proto3 (float32) | 2,686 | 2,171 | **−73%** | float32 ~7 sig | + library (2.9–5.8 KB br, §A) |
| X1 | Bespoke binary (float32) | 1,851 | 1,534 | −81% | float32 ~7 sig | **none** — new byte path† |
| **X2** | **Bespoke varint (quantized)** | **1,181** | **966** | **−88%** | lossy, bounded | **none** — new byte path† |

Per object: J0 = **224 B/obj** → X2 = **24.8 B/obj** (9× smaller). Reproducibility guards: protobuf base
= 22.0 B/obj (matches §E's ~21.5); X2 round-trip = 966/966 bytes, 443 checks, 0 failures (§E); X1's
number is trustworthy by structural extension (same framing, floats where X2 quantizes — not itself
round-tripped).

> **† "New byte path" is a dependency claim, not a footprint claim.** X1/X2 add *no third-party
> library* (their real edge over P/M/C). But their **decoder footprint is unmeasured** here: X2 can reuse
> the engine's `read_varint`/`zigzag` (~30 lines, `polyline.rs`), yet the object-walking — 7 anim slots,
> 6 osc slots, presence masks, `shape` — is *new* Rust, and it either **replaces** the live `Reflect::get`
> JS-object decoder or **coexists** with it (footprint then rises). Sizing that needs a full build
> (`feedback_measure_full_impl_not_probe_for_footprint`; §A's own correction), which is out of scope for
> a wire-size experiment. Do **not** read "none" as "~0 footprint."

**Findings (raw):**
1. **Dropping keys is the lever, not "going binary."** MessagePack/CBOR still *spell out* the field
   names, so they only reach −15…−20% — half the payload (the 51% key text) is untouched. The −73%…−88%
   tier requires a **schema-positional** layout (protobuf or bespoke), which carries *no* keys.
2. **Protobuf is a real raw win here (−73%)** — the *opposite* of the geometry case (§B, where protobuf
   was *worse* than JSON). Structured key+enum-heavy data is where protobuf's tag-dropping pays. But it
   is beaten on size by bespoke (float32 = 5 B/float + a tag byte per field), **and** it needs a library
   (§A: +2.9–5.8 KB brotli of permanent WASM) where a bespoke codec adds none — the decisive difference
   on the footprint axis §A found dominant.
3. **Varint quantization buys the last 36% over float32** (1,181 vs 1,851): the scenery scalars are
   mostly small integers/2-decimals that pack to 1–2 byte varints instead of 4-byte floats.

---

## C) The novel result — animation-config blocks compress *hardest* (centerpiece)

No prior doc measured `animate`/`oscillate`/`shape` encoding. They are **48% of the object bytes**
(4,676 of 8,734) and they shrink *more* than the base scalars:

| segment (`objects[]`) | JSON B | X2 B | shrink | why |
|---|---|---|---|---|
| base scalars | 4,055 | 475 | 8.5× | keys + `scale` float (see below) |
| `animate` | 3,490 | 363 | **9.6×** | nested `config{}`, enum strings `driver`/`preset`, `from`/`to`/`at` |
| `oscillate` | 1,031 | 85 | **12.1×** | `{amplitude, period, waveform}` × repeated slot keys |
| `shape` | 155 | 43 | 3.6× | `expr` strings are irreducible (`"16*cos(t)^3"`) |

**Why the animation blocks win biggest:** they are the most *structurally redundant* — every property
slot re-spells `"driver"`, `"config"`, `"responseDistance"`, `"preset"`, and the enum **values** are
long strings brotli-friendly but raw-expensive (`noWobble`×23, `time`×18, `sine`/`triangle`). A
schema-positional binary collapses each enum to **2 bits** and each slot to a **1-byte presence mask**.
`shape` is the floor: its `expr` source strings can't be quantized, so it only reaches 3.6×.

**The one field that resists — `scale`.** 36/39 objects have `scale ≠ 1`, and **9 are sky-drop
sentinels** (`0.00001…0.001` — a studio idiom to hide an object until a `from:0` animation grows it).
That 6-orders-of-magnitude range **defeats fixed-point**, so `scale` stays `float32` in X2 — **144 B =
30% of the entire 475-byte quantized base**. The single largest base cost is the one value the sentinel
idiom forces to a float. (A cleaner data model — an explicit `hiddenUntil` flag instead of `scale:1e-5`
— would let `scale` quantize too; noted, not in scope.)

---

## D) Compression caveat — does the RAW win survive brotli? (the honest column)

Tiger asked for raw, but the 06-21 doc's thesis was "brotli erases binary's edge." It does **not fully
hold here** — but it narrows the gap sharply:

| encoding | raw B | brotli B | gzip B | brotli/raw |
|---|---|---|---|---|
| J0 JSON | 9,787 | 1,168 | 1,401 | 12% |
| J1 JSON-elided | 8,162 | 1,156 | 1,349 | 14% |
| M MessagePack | 7,822 | **1,396** | 1,576 | 18% |
| C CBOR | 8,283 | **1,413** | 1,580 | 17% |
| P Protobuf | 2,686 | 946 | 1,069 | 35% |
| X1 float32 | 1,851 | 779 | 827 | 42% |
| **X2 varint** | **1,181** | **700** | 763 | 59% |

**Findings (compressed):**
1. **The raw win partially survives.** X2 brotli 700 vs J0 brotli 1,168 = still **−40%** after brotli
   (700 B saved becomes 468 B). So unlike geometry (§B, where LEB→brotli was ±0%), a schema-positional
   layout keeps a real edge on this key/enum-heavy structured data — brotli recovers the *key* and
   *enum-string* redundancy but not the *float-text* and *framing* overhead.
2. **But default-elision (J1) evaporates** (1,156 ≈ 1,168): brotli already crushes the repeated
   `"pitchDeg":0`. J1's value is entirely in the *raw* / un-brotli'd regime.
3. **MessagePack & CBOR are strictly dominated** — **larger than JSON after brotli** (1,396 / 1,413 vs
   1,168). Their binary framing compresses *worse* than clean repeated JSON text while their kept keys
   deny them a raw win. The "binary JSON" middle tier is a trap: pick JSON (smaller brotli, zero-dep) or
   go schema-positional; never MessagePack/CBOR for this payload.

---

## E) Precision & correctness — the quantized codec is proven, not asserted

**Per-property grains** (X2), chosen by semantic category, *not* a global scale:

| category | fields | grain | max error (½ grain) |
|---|---|---|---|
| metre | `s` (Δ), `lateral`, `elevationM`, worldSize, positional anim endpoints, distance `at`, `responseDistance` | ×100 (cm) | **5 mm** |
| degree | `rotation/pitch/rollDeg` + their anim endpoints/amplitudes | ×10 (0.1°) | **0.05°** |
| second | `period`, `responseDuration`, time `at` | ×100 | **0.005 s** |
| **float32** | **`scale`** + scale-slot anim endpoints | — | ~7 sig figs |

- **Empirically lossless on this data:** every authored value is ≤2 decimals and lands *exactly* on the
  grid (round-trip worst Δ = 1.4e-14, pure float noise). The 5 mm/0.05°/0.005 s bound only bites on
  finer-authored input.
- **Still 100× finer than the road it sits on:** the track wire is quantized to polyline **1.1 m** and
  elevation **0.1 m** (`polyline.rs`). A float32/protobuf scenery encoding carrying positions to 7 sig
  figs is *over-precise relative to its own track* — cm quantization is the honest grain.
- **Round-trip proof** (`verify.mjs`): encode → decode → deep-compare. **966/966 bytes consumed, 443
  numeric checks, 0 failures.** This guards the headline byte count against a silently-dropped field
  (which would make X2 look artificially small). `period > 0` is preserved (contract O9 divide-guard).
- **Encoder discipline:** the wire is author-order, not s-sorted, so X2 sorts before Δ-varint — safe
  because the engine re-sorts by `s` at construction.

---

## F) The `repeat` primitive (Tiger named it) — marginal *here*, decisive elsewhere

This project has **one** repeat object (`{interval:30, length:119}`), expanded client-side to 4 records
(+3, ≈ +600 B JSON). The `scenery-repeat-primitive` RFC (compact `{s, interval, count}` expanded at
emit) would carry it as **~1 record** — a real but tiny win on *this* config. Its lever is the
**repeat-heavy** case, already measured in §E of the 06-21 doc: **109 B compact vs 3,379 B flat** for a
3,405-object scene. The two levers are orthogonal and compose: the repeat primitive shrinks *how many
records exist*; X2 (this doc) shrinks *the bytes per record*. For a future thousands-of-trees-with-
per-instance-animation scene, apply both.

---

## Conclusion

For an un-compressed `EngineConfig` wire, the ranking is unambiguous on the **measured** axis (raw size),
and the footprint axis §A found dominant *plausibly* points the same way — but that half is unverified:

- **X2 — bespoke quantized varint — wins wire size at zero new dependency.** Smallest raw wire
  (**1,181 B, −88%**, measured + round-trip-proven), smallest brotli (700 B, −40%), and — unlike
  protobuf/CBOR/MessagePack (§A: +2.9–5.8 KB permanent WASM) — it adds **no third-party library**. Its
  *decoder footprint* is **unmeasured**: it can reuse the engine's `read_varint`/`zigzag` (`polyline.rs`),
  but the object-walking is new Rust and would replace-or-coexist-with the live JS-object decoder —
  bounding it needs a full build (§A; `feedback_measure_full_impl_not_probe_for_footprint`), out of scope
  here. So the "raw-winner = footprint-winner" coincidence §E saw for repeats is *likely* but not proven
  for animation-rich scenery. X2 is the most on-ethos regardless (Core Principle 1, zero libraries).
- **The killer levers are dropping keys (51% of the payload) and enum→bits** — not "binary" per se.
  MessagePack/CBOR keep keys and are *dominated* (larger than JSON after brotli).
- **`animate`/`oscillate`/`shape` compress hardest (9.6–12×)** — the novel finding; they are the most
  key/enum-redundant part, and the reason the whole-config win is as large as it is.
- **`scale` is the one field that must stay float** (the sky-drop-sentinel idiom's 6-order range) — 30%
  of the quantized base; a data-model cleanup (`hiddenUntil` flag) would recover it.
- **Free intermediate:** if a wire is ever added but stays JSON, **default-elision (J1, −17% raw)** is
  zero-cost and non-breaking (the hand-rolled decoder already treats absent-optional as default). But it
  vanishes under brotli — a raw-regime win only.

**Decision context (unchanged from 06-21):** none of this is worth building *until a config fetch
exists*. When it does, the choice is binary: **JSON (+ default-elision)** if the fetch is brotli'd and
decoder simplicity wins, or a **bespoke varint blob (X2)** if the fetch is un-compressed or
decode-latency-bound — reusing the polyline codec primitives, no new dependency. Protobuf/MessagePack/
CBOR lose on wire size (measured) *and* each carries a library cost X2 avoids. **Future-RFC hook:** an
`engine-config-wire` codec (X2) that shares
`read_varint`/`zigzag` with the polyline channel; gate it on a real fetch path + a measured
decode-latency or bundle-size target (per `feedback_optimization_rfc_profile_gate`).
