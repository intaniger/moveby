# Task: Encoded Elevation — A Parallel Elevation Channel (Producer + Consumer Codec)

<!--
  RFC LIFECYCLE — a guarded finite automaton M = (Q, Σ, δ, q₀, F). Formal model + binding rules
  in CLAUDE.md § "SDLC & RFC Lifecycle". States (8): proposed → answered → accepted →
  in-progress:N → verified:N → implemented → in-review → approved. (status / phase / phases_total /
  priority / decided semantics live there.)
-->

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_index.md (the board). RFC lifecycle FSM: CLAUDE.md § "SDLC & RFC Lifecycle". -->

## Summary

Give the road a real-world **elevation channel**: a second optional encoded string, aligned 1:1 with
the lat/lng polyline, carrying one decimetre delta per point. This RFC owns the **wire format and both
of its endpoints** — a TypeScript **producer** script (mirrors `encoded-polyline.mts`) and a Rust/WASM
**consumer** decoder (mirrors `decode`/`from_polyline`). The load-bearing asymmetry that shapes the
whole design: Google *encodes* the polyline for us (the Routes API returns `encodedPolyline`), but the
**Elevation API returns raw floats** — so *we* own the encoder, which is why it lives in the producer
script, not in WASM. The key scope decision: this RFC stops at a tested `decode_elevation(&str) ->
Vec<f32>`; wiring the decoded vector into `from_polyline` (grade derivation, `y` integration, the
camera ride) is **deferred to `hills.md` by choice** and specified here as a precise *handoff*, not
implemented — to actually move the road it needs hills' `integrate_track`→`y`, so doing it now would
either relocate an inert stub one layer down (a populated-but-unread `grade`) or pull hills' data
model wholesale into this RFC (OQ #1's rejected alternative — decided: **codec-only**). The tradeoff accepted: decimetre quantisation (≤0.05 m round-trip error),
below the source DEM's metre-class resolution and the polyline's ~1.1 m horizontal floor.

---

## Context

### What exists today

The horizontal importer is live and green (`polyline.rs`, 17/17 `cargo test`). Its decode primitives
are **already factored** and reused verbatim here:

- `read_varint(bytes, i) -> Option<i64>` (`polyline.rs:17`) — one Google-polyline varint, **truncation-safe**:
  returns `None` (not a panic) when the continuation bit is set but no successor byte exists. This is
  §7 *fail-loud-not-silent* hygiene for a malformed **build-time-baked** string (see Threat model below).
- `zigzag(acc) -> i64` (`polyline.rs:31`) — even → `+acc/2`, odd → `−(acc+1)/2`.
- `decode(encoded) -> Vec<(f64,f64)>` (`polyline.rs:44`) — **two** varints per point (lat then lng),
  delta-accumulated from `0`, scaled `×1e-5`. Absolute lat/lng out; the relative-isation (subtract
  `lat0,lng0`) happens *downstream* in `project_enu`.

> **Threat model (load-bearing for §7 scope).** The polyline and elevation strings are **generated at
> build time** by the producer scripts and **baked, developer-verified, into `page.tsx`** — there is
> **no runtime user input**. So `decode`/`decode_elevation` fail-loud behaviour is **defensive hygiene
> against a malformed baked constant** (catch a paste typo at build/test), **not** adversarial hardening.
> An adversarial review of the shared `read_varint`/`zigzag`/accumulators (workflow `w0ak2fl2y`,
> 2026-06-09) catalogued real panic / silent-garbage paths on pathological strings (≥14-chunk runs,
> `i64::MAX` varints, out-of-alphabet / multibyte bytes); they are **ADVISORY, not BLOCKING** here —
> such strings cannot arise from the build-time producer, so the family is **not hardened, by decision**
> (no defending against inputs that can't occur).

There is **no encoder** anywhere in the crate — `decode` has no inverse, because Google encodes the
polyline. The deployed page calls `wasm.Engine.from_polyline(atob(<base64>))` (`page.tsx:17`) — a
**single** base64 arg (base64-wrapped so the polyline's `@ \ ? `` chars survive the TS template literal).

### The producer sibling

`encoded-polyline.mts` (now `apps/web/scripts/`, relocated by S1) fetches a route from Google's Routes API and prints the
**already-encoded** `encodedPolyline`. It is the structural template for this RFC's producer. Two facts
that constrain the producer phase:

- **No test harness exists for `.mts`.** Root `package.json` has no `test` script; devDeps are only
  `prettier`/`turbo`/`typescript`. So the producer cannot lean on a TS test runner — it self-checks
  inline and the **cross-language contract is pinned authoritatively on the Rust side** (where `cargo
  test` infra exists).
- **No wired runner.** `npm run polyline` is aspirational (no such script; `@googlemaps/routing` is not
  installed). The project is on `bun@1.3.10`, which runs `.mts` natively. Like the polyline sibling, this
  RFC's producer uses the **official Google SDK** — `@googlemaps/google-maps-services-js` (the Elevation
  analog of the polyline's `@googlemaps/routing`) plus `@googlemaps/polyline-codec` (`decode`, for
  batching) — so it carries **two build-time devDeps** (installed into `apps/web`, S1) and runs as
  `bun run <path>.mts "<polyline>"`.

### The forced asymmetry — why the encoder lives in the producer, not in WASM

```
  LAT/LNG  (horizontal shape)                      ELEVATION  (vertical shape)
  ─────────────────────────────                    ─────────────────────────────
  start/end ─► Google Routes API                   encoded polyline ─► Google Elevation API
                 │ Google ENCODES (their job)                             │ returns RAW floats[]  ◄── NOT encoded
                 ▼                                                        ▼
        encodedPolyline : string                          encodeElevation()  ◄── WE encode   [producer .mts]
                 │  (encoded-polyline.mts prints it)                      │   (the inverse of decode_elevation)
                 ▼                                                        ▼
            decode()  ◄────────── Rust / WASM ──────────►  decode_elevation()        [consumer — THIS RFC]
                 │                                                        │
                 ▼                                                        ▼
          Vec<(lat,lng)>                                           Vec<f32> (metres)
                       └───────────► from_polyline(enc, encElev?) ◄───────────┘    [HANDOFF → hills.md]
```

For the polyline, decode has no committed encoder because the encoder is *Google's*. For elevation the
Elevation API hands back a raw `results[].elevation` array, so **someone must encode**. The producer is
that someone. This is not a stylistic choice — it is forced by the two APIs' shapes, and it is exactly
the "producer (scripts) / consumer (WASM, like `from_polyline`)" split this task asks for.

---

## Decision

1. **Elevation is a second, optional encoded string**, aligned 1:1 with the polyline's vertices —
   `from_polyline(encoded, encoded_elevation?)`. The 2-D polyline stays a byte-valid Google polyline;
   omitting the channel reproduces today's flat road exactly.
2. **One varint per point, decimetre fixed-point (`×1e1`), delta + zig-zag + varint** — the *identical*
   algorithm as the polyline, one value per point instead of two. The Rust **consumer**
   (`decode_elevation`) reuses `read_varint` + `zigzag` verbatim; the TypeScript **producer**
   (`encodeElevation`) is their exact inverse.
3. **The encoder lives in the producer script** (TS), because the Elevation API returns raw floats
   (§Context asymmetry). The WASM crate ships **only** the decoder — mirroring how it ships only the
   polyline decoder.
4. **Scope = the codec, end-to-end, both languages.** This RFC delivers a tested
   `decode_elevation(&str) -> Vec<f32>` and the producer that feeds it. It does **not** implement the
   `from_polyline` change, grade derivation, or `y` integration — to move the road they need
   `integrate_track`→`y` (`hills.md`'s data model); they are specified in §Handoff to hills.md and left
   for hills to land. (Why not here: see §Relationship to hills.md — doing them now either ships a
   populated-but-unread `grade` — an inert stub the §7 / no-stub rule forbid — or pulls hills' data model
   wholesale into this RFC, which is OQ #1's rejected alternative — now decided: **codec-only**.)
5. **The cross-language contract is a single conformance vector** — one tiny `(elevations, string)`
   pair, hand-derivable, checked on **both** sides: the Rust decoder must produce the elevations from
   the string, the TS encoder must produce the string from the elevations. Agreement on the shared
   vector ⇒ interoperability by transitivity.

---

## Architecture / Design

### 1. Wire format (one value per point)

Per point, the channel carries **one** signed elevation delta (vs the polyline's two — lat then lng):

```
   per point i:
     1. quantise:   e_dm[i] = round(elev_m[i] · 10)            metres → decimetres (i64)
     2. delta:      d       = e_dm[i] − e_dm[i−1]              (e_dm[−1] = 0  ⇒ first delta is absolute)
     3. zig-zag:    zz      = (d << 1) ^ (d >> 63)             non-negative; small for small |d|
     4. varint:     5-bit chunks LSB-first, 0x20 continuation bit on all but the last, then + 63 → ASCII
   decode inverts 4→1.  read_varint + zigzag already do steps 4 and 3⁻¹.
```

- **Scale `1e1` (decimetre).** Finer than SRTM's metre-class vertical resolution and below the polyline's
  `1e-5° ≈ 1.1 m` horizontal floor — no real terrain information is lost — while keeping deltas tiny so the
  string stays short. A 4.4 m step → `Δ=44 dm` → `zz=88` → 2 chars; a ≤1.5 m step → `zz≤31` → **1 char**.
  (Metre quantisation — coarser still, ≈ −9 to −39 % smaller and provably lossless against the source DEM —
  was weighed in OQ #6 → **decimetre kept**; see §Encoding alternatives considered.)
- **Absolute out, like `decode`.** Because the first delta is taken from `0`, `decode_elevation` returns
  *absolute* decimetre-quantised metres — exactly as `decode` returns absolute lat/lng. The consumer
  (hills' importer) takes only **differences** for grade, so the absolute offset is irrelevant (the same
  way `project_enu` discards `lat0,lng0`). Keeping decode a pure mirror of `decode` is the DRY win.

### 1b. Anatomy of an encoded character — what the bytes mean (answers Open Q #7)

Step 4 above is the inherited Google-polyline varint. Two mechanisms ride in **every output character**,
and they are easy to conflate — this is the line-by-line meaning of an encoded byte (Core Principle 2 on
the borrowed primitive).

After undoing the `+63` shift, each character is **6 bits** (the printable-ASCII budget `?`..`~` = ASCII
`63..126` = 64 values = 6 bits — that is *why* the codec does `±63`):

```
   one encoded char, as its 6 raw bits (value 0..63):

      bit:  5     4  3  2  1  0
           [ C ] [ d  d  d  d  d ]
             │       └──────────── 5 DATA bits — one 5-bit chunk of THIS number, LSB-first
             └──────────────────── CONTINUATION (0x20 = 32 = bit 5):
                                      1 → one more chunk of the SAME number follows
                                      0 → this is the last chunk of this number
```

- **`0x20` is not a point count.** It is a single flag meaning *"this number isn't finished — read one
  more char for it."* It chains the chunks of **one integer**; it says nothing about how many points
  follow. (The `read_varint` guard at `polyline.rs:21` keys on this exact bit.)
- **Why 5 data bits?** `5 = 6 printable-bits − 1 continuation-bit`. Nothing to do with points — purely
  the printable-ASCII budget minus the one bit spent on the flag.

Worked on the conformance fixture's middle value, `zz = 88` → `"wA"`:

```
   88 = 0b1011000
    chunk 0:  88 & 0x1f = 0b11000 = 24      88>>5 = 2  (≠0 → more follows)
              set cont:  0x20|24 = 56   +63 = 119 = 'w'   ← C bit SET ("read another")
    chunk 1:   2 & 0x1f = 0b00010 =  2       2>>5 = 0  (done)
              cont clear:        2   +63 =  65 =  'A'   ← C bit CLEAR ("last chunk")
   ⇒ 88 → "wA"  (ONE integer over two chars, NOT two integers)
```

**Is the continuation bit required — can't the string length tell us the boundaries?** No. The length
gives the *total byte count*, not where one number ends and the next begins — and that boundary is
exactly what varints need, because each value is **variable-width** (a `Δ=0` is one char `?`; a big delta
is 2+). The chars are a flat run with **no separators**:

```
   "?wA?n@"  — 6 chars. With the continuation bit, the cuts are unambiguous:
      ?   |  w A  |  ?   |  n @        cont bits: '?'=0 · 'w'=1,'A'=0 · '?'=0 · 'n'=1,'@'=0
      1-char  2-char  1-char  2-char    →  4 numbers ✓
   Without it the same 6 chars could be 6 numbers (1+1+1+1+1+1), 3 (2+2+2), … — undecidable.
```

Even *knowing* "4 numbers" would not tell you they split `1+2+1+2` rather than `2+1+2+1`. The only
length-only alternatives are **fixed-width** integers (pad every delta to the max width — which throws
away the whole compression: a flat road would stop being one byte per point) or an **explicit separator**
byte (strictly more expensive). The continuation bit is the cheapest possible self-delimiter — it costs
**zero extra bytes** because it rides in the 6th bit the printable budget already gives us free. This is
the standard LEB128 / VLQ design; length-inference only works for *fixed*-width encodings, and varints
are variable-width precisely to keep small values small.

### 2. The conformance vector — the cross-language contract

One hand-derivable pair pins the format on both sides. It is small enough to verify with a pencil and
exercises every interesting case in four points: **first-from-0, a multi-char varint, a zero delta, and
a negative delta.**

```
   E (metres)   :  [ 0.0 ,  4.4 ,  4.4 ,  2.0 ]
   e_dm         :  [  0  ,  44  ,  44  ,  20  ]
   delta d      :  [  0  ,  44  ,   0  , −24  ]
   zig-zag zz   :  [  0  ,  88  ,   0  ,  47  ]        (−24: (−24<<1)^(−24>>63) = (−48)^(−1) = 47 ✓)
   varint chars :    "?"   "wA"   "?"   "n@"
       0  → 0x00            +63 = 63  = '?'
       88 → [56, 2]         +63 = [119, 65]  = "wA"     (56 = 0x20|24,  2 = last chunk)
       0  → 0x00            +63 = '?'
       47 → [47, 1]         +63 = [110, 64]  = "n@"     (47 = 0x20|15,  1 = last chunk)

   ⇒  S  =  "?wA?n@"
```

Decoding `S` back: `0 → 0.0`, `+88→zz44 → 4.4`, `+0 → 4.4`, `+47→zz−24 → 2.0`. Round-trips exactly.
`S` and `E` are checked into **both** test surfaces (Rust `cargo test`; TS inline self-check).

### 3. Consumer — `decode_elevation` (Rust / WASM)

A thin loop over the already-factored primitives — **not** new bit-twiddling:

```rust
// Decode the optional elevation channel: ONE varint per point (decode() reads two), decimetre
// fixed-point (×1e-1). Reuses read_varint + zigzag verbatim — the per-point codec is the SAME
// primitive the polyline decoder uses. Returns ABSOLUTE elevations in metres (the first delta is
// from 0, exactly as decode() accumulates lat/lng from 0). Truncation-safe: a final varint with its
// continuation bit set but no successor byte drops the incomplete point and ends decoding — never
// panics on the build-time-baked string reaching it via Engine::from_polyline (§7 hygiene).
pub fn decode_elevation(encoded: &str) -> Vec<f32> {
    let bytes = encoded.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    let mut e = 0i64; // decimetres, accumulated from 0
    while i < bytes.len() {
        let Some(de) = read_varint(bytes, &mut i) else { break }; // None ⇒ truncated → drop & stop
        e += zigzag(de);
        out.push(e as f32 * 1e-1); // decimetres → metres
    }
    out
}
```

`decode_elevation("") == []` (empty channel = no points). It mirrors `decode` line-for-line, minus the
second varint read.

### 4. Producer — `encoded-elevation.mts` (TypeScript)

Mirrors `encoded-polyline.mts`: read `GOOGLE_MAPS_API_KEY` (already set in `apps/web/.env`; bun
auto-loads it when run from `apps/web`, so a plain `process.env.GOOGLE_MAPS_API_KEY` read suffices),
take the encoded polyline as `argv`, fetch, print. The only new codec logic is `encodeElevation`, the exact inverse of `decode_elevation`. Uses **two**
official Google build-time SDKs: `@googlemaps/google-maps-services-js` (the Elevation client, analog of the
polyline's `@googlemaps/routing`) and `@googlemaps/polyline-codec` (`decode`, needed for batching — §below).
Composes with the polyline script.

```ts
// The exact inverse of Rust decode_elevation, and the same algorithm as Google's polyline encoder,
// one value per point: decimetre fixed-point, delta from previous (first from 0), zig-zag, 5-bit
// LSB-first varint with the 0x20 continuation bit, +63 → ASCII. JS bitwise ops are 32-bit signed —
// safe here: deltas are a few hundred dm and the absolute first value is well under 2^31.
export const encodeElevation = (elevsMeters: number[]): string => {
  let prev = 0 // previous decimetre value
  let out = ''
  for (const m of elevsMeters) {
    const dm = Math.round(m * 10)
    let v = dm - prev
    prev = dm
    v = v < 0 ? ~(v << 1) : v << 1 // zig-zag → non-negative
    while (v >= 0x20) {
      out += String.fromCharCode((0x20 | (v & 0x1f)) + 63)
      v >>>= 5
    }
    out += String.fromCharCode(v + 63)
  }
  return out
}

import { Client, type LatLngLiteral } from '@googlemaps/google-maps-services-js'
import { decode } from '@googlemaps/polyline-codec'

// Elevation API per-request cap on positional `locations`: 512 points (URL limit 16384 chars; 512 decoded
// pairs fit). Longer routes are batched across requests.
const ELEVATION_MAX_LOCATIONS = 512

// Pure, unit-tested seam (§8): split into ≤max-sized chunks, in order, each item in exactly one chunk.
export const chunk = <T>(xs: T[], max: number): T[][] => {
  const out: T[][] = []
  for (let i = 0; i < xs.length; i += max) out.push(xs.slice(i, i + max))
  return out
}

// The Elevation API returns one result per location, in order — 1:1 vertex alignment is the channel's core
// invariant. BATCHING forces a decode: an `enc:` substring decodes from the wrong origin (deltas accumulate
// from point 0), so we decode the whole polyline (official @googlemaps/polyline-codec — build-time only; the
// WASM crate still ships ONLY the Rust decoder), chunk ≤512, request each chunk, and concatenate in order.
// Concatenation preserves global vertex order ⇒ alignment holds. Fail loud on a non-OK or short-count chunk.
const client = new Client({})
const fetchElevations = async (polyline: string): Promise<number[]> => {
  const coords: LatLngLiteral[] = decode(polyline).map(([lat, lng]) => ({ lat, lng }))
  const out: number[] = []
  for (const locations of chunk(coords, ELEVATION_MAX_LOCATIONS)) {
    const { data } = await client.elevation({ params: { locations, key: apiKey } })
    if (data.status !== 'OK' || data.results.length !== locations.length)
      throw new Error(`Elevation API: ${data.status}${data.error_message ? ` — ${data.error_message}` : ''}`)
    out.push(...data.results.map((r) => r.elevation))
  }
  return out
}
```

An **inline self-check** at load asserts `encodeElevation(E) === S` for the conformance vector and
throws on drift — so a format mismatch can never silently ship (§7):

```ts
if (encodeElevation([0.0, 4.4, 4.4, 2.0]) !== '?wA?n@')
  throw new Error('encodeElevation conformance drift — does not match decode_elevation’s fixture')
```

---

## Unit Tests — the self-describing test gate (TDD)

> **Write these first (red), then implement `decode_elevation` / `encodeElevation` until green.**
> They *are* the Phase-1/Phase-2 objective gates, expanded so each test reads as one sentence of the
> specification. Four design rules make them a spec a human can read instead of bit-math:
>
> 1. **The test name is the spec** — skim the names and you know everything the codec promises.
> 2. **The bit-math is quarantined** — it appears exactly twice (the one shared *conformance
>    fixture*, and one small clearly-labelled *inverse helper* per side) and **never inside a test
>    body**. Test bodies assert behaviour in plain metres.
> 3. **Both sides are covered** — the Rust **consumer** (`cargo test`) and the TypeScript
>    **producer** (`bun test` — the runner is built into Bun, so **no dependency is added**, honouring
>    the no-new-libraries rule).
> 4. **The two sides are tied together** by the single conformance fixture both must satisfy — that
>    agreement *is* the cross-language contract (§2). Every fixture below was checked against a
>    reference implementation before being written here (`feedback_verify_review_finding_before_fixing`).

### Spec at a glance — what the codec guarantees

| # | Guarantee (the spec, in one line) | Consumer `decode_elevation` | Producer `encodeElevation` |
|---|---|:--:|:--:|
| 1 | An **omitted** channel means "no elevation" → empty in, empty out | `decode("") == []` | `encode([]) == ""` |
| 2 | **One fixture pins both languages** (the cross-language contract) | ✓ decodes it | ✓ encodes it |
| 3 | Decoded heights are **absolute metres** — deltas are a wire detail the reader never sees | ✓ | — |
| 4 | A **flat road is ~one byte per point** (every repeat is a zero-delta `?`) | — | ✓ |
| 5 | Heights **snap to the nearest decimetre**; round-trip error is **never > 0.05 m** | ✓ | ✓ |
| 6 | **Downhill / below-sea-level** roads survive (negative deltas & heights) | ✓ | ✓ |
| 7 | **Encode → decode is identity** within a decimetre, for *any* profile — the headline | ✓ | ✓ |
| 8 | A **truncated** channel drops the cut-off point and **never panics** (build-time hygiene) | ✓ | ✓ (mirror) |
| 9 | Encoding is **deterministic** | — | ✓ |

### The one shared fixture (the cross-language contract)

Four points, each a different case, so a single pair pins the whole format on both sides:

```
profile = [ 0.0 , 4.4 , 4.4 , 2.0 ]  metres          string = "?wA?n@"
            │     │     │     └ −2.4 drop  → negative delta   "n@"   ④
            │     │     └────── no change   → zero delta      "?"    ③
            │     └──────────── +4.4 rise   → 2-char varint   "wA"   ②
            └────────────────── from zero   → absolute first  "?"    ①
```

The consumer must turn the string into the profile; the producer must turn the profile into the
string. Agree here ⇒ interoperate everywhere (§2). *(Reference-checked before landing in this doc.)*

### Consumer suite — `tests/polyline_test.rs` (`cargo test`)

```rust
use wasm_engine::polyline::decode_elevation;

// The cross-language contract (see "one shared fixture"). The producer asserts the exact inverse.
const CONFORMANCE_PROFILE: [f32; 4] = [0.0, 4.4, 4.4, 2.0];
const CONFORMANCE_STRING:  &str     = "?wA?n@";

// Test-only inverse of the channel. The SHIPPED encoder is the TypeScript producer; this exists
// only to drive the round-trip property over many profiles, and is itself pinned to the conformance
// fixture (`the_test_encoder_matches_the_conformance_string`) so it cannot silently drift.
fn encode_elevation(elevs: &[f32]) -> String {
    let mut out = String::new();
    let mut prev = 0i64;
    for &m in elevs {
        let dm = (m * 10.0).round() as i64;
        let d = dm - prev;
        prev = dm;
        let mut v = (d << 1) ^ (d >> 63); // zig-zag → non-negative
        while v >= 0x20 {
            out.push(((0x20 | (v & 0x1f)) as u8 + 63) as char);
            v >>= 5;
        }
        out.push((v as u8 + 63) as char);
    }
    out
}

// Assert two elevation profiles agree within a tolerance — in metres, so failures read in metres.
fn assert_profile(actual: Vec<f32>, expected: &[f32], tol_m: f32, what: &str) {
    assert_eq!(actual.len(), expected.len(), "{what}: expected {} points, got {}", expected.len(), actual.len());
    for (i, (a, e)) in actual.iter().zip(expected).enumerate() {
        assert!((a - e).abs() <= tol_m, "{what}: point {i} = {a} m, expected {e} m (±{tol_m} m)");
    }
}

#[test]
fn an_omitted_channel_decodes_to_no_points() {
    // The channel is OPTIONAL: an empty string carries no elevation, so the road stays flat.
    assert!(decode_elevation("").is_empty());
}

#[test]
fn the_conformance_string_decodes_to_the_conformance_profile() {
    // The cross-language contract — the TypeScript producer asserts the exact inverse of this.
    assert_profile(decode_elevation(CONFORMANCE_STRING), &CONFORMANCE_PROFILE, 1e-4, "conformance");
}

#[test]
fn decoded_heights_are_absolute_metres_not_relative_deltas() {
    // Deltas are a wire detail. A road that climbs then returns must report the SAME absolute
    // height it started at — not a running difference.
    let road = [10.0, 12.0, 15.0, 12.0, 10.0];
    assert_profile(decode_elevation(&encode_elevation(&road)), &road, 0.05, "absolute heights");
}

#[test]
fn downhill_and_below_sea_level_heights_survive() {
    // Negative deltas (downhill) and negative absolute heights (below the datum) round-trip — the
    // zig-zag step is what keeps a small negative step one byte.
    let road = [5.0, 0.0, -3.4, -3.4, -20.0];
    assert_profile(decode_elevation(&encode_elevation(&road)), &road, 0.05, "below sea level");
}

#[test]
fn heights_are_stored_to_the_nearest_decimetre() {
    // The accepted precision tradeoff: 0.1 m steps, so round-trip error is at most HALF a decimetre
    // (0.05 m) for ANY value — finer than the source DEM, so no real terrain detail is lost.
    let road = [0.04, 4.47, 4.42, 100.06, -7.99]; // none land on an exact decimetre
    assert_profile(decode_elevation(&encode_elevation(&road)), &road, 0.05, "decimetre precision");
}

#[test]
fn a_truncated_channel_drops_the_cut_off_point_and_never_panics() {
    // FAIL-LOUD-NOT-SILENT hygiene on the build-time-baked input (reaches Engine::from_polyline). A final
    // varint whose continuation bit is set but whose next byte is missing is DROPPED, not a panic.
    assert_eq!(decode_elevation("?_"), vec![0.0]); // "?" = one good point (0 m); "_" opens a varint that never closes
    assert!(decode_elevation("_").is_empty());      // a lone truncated varint yields nothing — still no panic
}

#[test]
fn encode_then_decode_is_an_identity_within_a_decimetre_for_every_profile() {
    // THE headline property. Whatever the producer is handed, decoding what it encoded returns the
    // same road within tolerance — empty, flat, steep climbs, dives, and below zero.
    for road in [
        vec![],
        vec![0.0],
        vec![3.3, 3.3, 3.3, 3.3],         // flat
        vec![0.0, 100.0, 250.5, 1000.0],  // big climbs → multi-byte varints
        vec![0.0, -50.0, -50.0, 7.7],     // dive, hold, rise
    ] {
        assert_profile(decode_elevation(&encode_elevation(&road)), &road, 0.05, "round trip");
    }
}

#[test]
fn the_test_encoder_matches_the_conformance_string() {
    // Pins the test-only encoder to the SAME fixture as the shipped producer, so the round-trip
    // property above cannot pass on a self-consistent but wrong codec.
    assert_eq!(encode_elevation(&CONFORMANCE_PROFILE), CONFORMANCE_STRING);
}
```

### Producer suite — `apps/web/tests/encoded-elevation.test.mts` (`bun test`)

> Tests live in a **`tests/` folder, not beside the code** (Tiger's standing rule; mirrors the Rust
> `tests/polyline_test.rs` integration crate). So the producer suite sits in `apps/web/tests/` and
> imports the pure exports from `../scripts/encoded-elevation.mts`.

> **Testability prerequisite:** the producer script must guard its side-effecting entrypoint behind
> `if (import.meta.main) main()` (Bun) so that *importing* `encodeElevation`/`chunk` for a test does
> **not** fire the Elevation-API fetch or read `GOOGLE_MAPS_API_KEY`. `encodeElevation` and `chunk` are
> pure functions; `fetchElevations`/`main` are the impure shell (network + `@googlemaps/polyline-codec`
> decode) and stay out of the unit suite (the live round-trip is the manual gate in Phase 2).

```ts
// run with `bun test` — the runner is built into Bun; no dependency is added.
import { describe, it, expect } from "bun:test";
import { encodeElevation, chunk } from "../scripts/encoded-elevation.mts";

// The cross-language contract — identical to the Rust consumer test.
const CONFORMANCE_PROFILE = [0.0, 4.4, 4.4, 2.0];
const CONFORMANCE_STRING  = "?wA?n@";

// Test-only inverse. The SHIPPED decoder is Rust `decode_elevation`; this mirror exists ONLY to
// drive the round-trip property in-language, and is pinned to the conformance fixture (last test)
// so a matched pair of inverse bugs can't hide.
const decodeForTest = (s: string): number[] => {
  const out: number[] = [];
  let e = 0, i = 0;                              // e = decimetres, accumulated from 0
  while (i < s.length) {
    let acc = 0, shift = 0, last = false;
    while (i < s.length) {
      const c = s.charCodeAt(i++) - 63;
      acc |= (c & 0x1f) << shift;
      shift += 5;
      if (c < 0x20) { last = true; break; }      // continuation bit clear → final chunk
    }
    if (!last) break;                            // truncated final point → drop it
    e += acc & 1 ? -((acc + 1) >> 1) : acc >> 1; // zig-zag
    out.push(e / 10);                            // decimetres → metres
  }
  return out;
};

const within = (a: number[], b: number[], tol: number) => {
  expect(a.length).toBe(b.length);
  a.forEach((v, i) => expect(Math.abs(v - b[i])).toBeLessThanOrEqual(tol));
};

describe("the elevation channel — producer (encodeElevation)", () => {
  it("encodes the conformance profile to the conformance string (the cross-language contract)", () => {
    expect(encodeElevation(CONFORMANCE_PROFILE)).toBe(CONFORMANCE_STRING);
  });

  it("encodes an empty profile to an empty string", () => {
    expect(encodeElevation([])).toBe("");
  });

  it("encodes each unchanged height as a single zero-delta byte (a flat road is ~one byte/point)", () => {
    expect(encodeElevation([0.0, 0.0, 0.0, 0.0])).toBe("????");               // flat at the datum
    expect(encodeElevation([4.4, 4.4])).toBe(encodeElevation([4.4]) + "?");   // a repeat adds one "?"
  });

  it("snaps every height to the nearest decimetre before encoding", () => {
    expect(encodeElevation([4.47])).toBe(encodeElevation([4.5])); // both → 45 dm
    expect(encodeElevation([4.44])).toBe(encodeElevation([4.4])); // both → 44 dm
  });

  it("is deterministic — the same profile always encodes to the same string", () => {
    const road = [0.0, 12.3, -4.5, 99.9];
    expect(encodeElevation(road)).toBe(encodeElevation(road));
  });

  it("round-trips any profile back to within a decimetre (encode → decode)", () => {
    for (const road of [
      [0.0],
      [3.3, 3.3, 3.3],
      [0.0, 100.0, 250.5, 1000.0],   // big climbs
      [5.0, 0.0, -3.4, -20.0],       // dive, below sea level
      [0.04, 4.47, 100.06, -7.99],   // off-decimetre values
    ]) within(decodeForTest(encodeElevation(road)), road, 0.05);
  });

  it("its test-mirror decoder agrees with the shipped decoder on the conformance fixture", () => {
    within(decodeForTest(CONFORMANCE_STRING), CONFORMANCE_PROFILE, 1e-4);
  });
});

describe("the elevation channel — producer batching (chunk)", () => {
  it("keeps a route that fits one request (≤512 pts) as a single chunk", () => {
    const xs = Array.from({ length: 242 }, (_, i) => i); // Highway-101 size → one request, no real batching
    expect(chunk(xs, 512)).toEqual([xs]);
    expect(chunk([], 512)).toEqual([]);                  // empty route → no requests
  });

  it("splits a >512-pt route into ≤512 chunks that concatenate back in order (1:1 alignment preserved)", () => {
    const xs = Array.from({ length: 1100 }, (_, i) => i);
    const chunks = chunk(xs, 512);
    expect(chunks.map((c) => c.length)).toEqual([512, 512, 76]); // 1100 = 512 + 512 + 76
    expect(chunks.flat()).toEqual(xs);                            // every vertex once, original order
  });
});
```

### How the suites map to the phase gates

- **Phase 1 (consumer)** is green when `cargo test` passes the **8 consumer tests** — they need only
  `decode_elevation` + the test-only `encode_elevation` inverse; no producer, no network.
- **Phase 2 (producer)** is green when `bun test` passes the **9 producer tests** (7 codec + 2 batching)
  — they need only the pure `encodeElevation` / `chunk`; the live Elevation-API round-trip stays a
  **manual** gate (needs a key).
- The **conformance** and **round-trip** tests appear on **both** sides on purpose — that overlap is
  the cross-language contract made executable.

---

## Implementation Plan

> **T5 comprehension-gate scope — BINDING.** At each phase boundary the unpredictable ≤3-line
> comprehension question **MUST NOT** drill into *how an individual point is encoded* — the delta →
> zig-zag → 5-bit-varint → `+63` bit mechanics. Those mechanics are a **settled primitive inherited
> verbatim** from the polyline `decode`/`read_varint`/`zigzag` (already traced, committed, and green),
> and they are already covered by the **objective** gate (the conformance vector + round-trip + truncation
> tests). Re-quizzing them tests rote recall of borrowed code, not the understanding *this* RFC adds. The
> question MUST instead target the **new surface**: the producer↔consumer asymmetry (why the encoder is in
> TS), the 1:1 vertex-alignment invariant and what breaks it (dedupe), the absolute-vs-relative handoff,
> the cross-language contract (how the conformance vector pins both languages), and the
> truncation/fail-loud guarantee. This is Core Principle 2 applied to what is genuinely new, not to the
> shared primitive. **Two phases (`phases_total: 2`).**

### Phase 1 — Consumer codec + decoder tests (Rust only) · prereq: none

1. Add `pub fn decode_elevation(encoded: &str) -> Vec<f32>` to `polyline.rs` (the body in §3),
   reusing `read_varint` + `zigzag` — **do not** re-spell the varint loop (§20 DRY).
2. In `tests/polyline_test.rs` (all tests live in `tests/`; test-only helpers sit at file top, like
   `centerline_xz`):
   - **Conformance:** `decode_elevation("?wA?n@")` ≈ `[0.0, 4.4, 4.4, 2.0]` (within `1e-4`).
   - **Truncation regression** (mirrors `decode_does_not_panic_on_truncated_varint`): a trailing
     continuation-set byte with no successor drops the incomplete point and does not panic — e.g.
     `decode_elevation("?w_").len() == 1`.
   - **Round-trip property:** add a `#[cfg(test)] fn encode_elevation(&[f32]) -> String` test helper
     (the inverse; the *shipped* encoder is the TS producer — this exists only to exercise the decoder
     over many profiles), and assert `decode_elevation(&encode_elevation(&E)) ≈ E` within **0.05 m**
     (the decimetre half-ULP) across profiles including negatives, zeros, and multi-chunk jumps. Also
     assert `encode_elevation(&[0.0,4.4,4.4,2.0]) == "?wA?n@"` — pinning the test-helper to the *same*
     vector the TS producer is pinned to, so all three implementations provably agree.
3. **Test gate (objective):** `cargo test` green — the **Consumer suite** (§Unit Tests, 8 self-describing
   tests: omitted-channel, conformance, absolute-heights, below-sea-level, decimetre-precision,
   truncation-safety, round-trip-identity, encoder-pin); existing tests unaffected.
4. **Comprehension gate (subjective):** per the binding callout — e.g. *"`decode_elevation` returns
   absolute metres, yet the importer never needs the absolute value — why is that, and which existing
   stage is the precedent?"* (Not: "walk me through the 5-bit chunking.")

### Phase 2 — Producer script + cross-language contract (TypeScript) · prereq: Phase 1

5. Author `encoded-elevation.mts` (§4) in `apps/web/scripts/` (OQ #2 → resolved): `encodeElevation`, the
   pure `chunk`, the batching `fetchElevations` (`decode` → `chunk` ≤512 → concat), the inline conformance
   self-check, and an `argv`/usage guard + fail-loud `main` modeled on `encoded-polyline.mts`.
6. Wire the runner: confirm `bun run <path>/encoded-elevation.mts "<polyline>"` works (the two
   `@googlemaps/*` devDeps installed by S1); add the `package.json` runner script (OQ #2). Document the
   compose chain with `encoded-polyline.mts`.
7. **Test gate (objective):** `bun test` green — the **Producer suite** (§Unit Tests, 9 tests: 7 codec
   — conformance, empty, flat-one-byte-per-point, decimetre-snapping, determinism, round-trip, mirror-pin
   — plus 2 batching `chunk` tests). Plus a **manual** live check: running the script on a real polyline
   prints a string that `decode_elevation` round-trips to the fetched profile within 0.05 m (requires
   `GOOGLE_MAPS_API_KEY` — the *automated* contract is the suite's conformance + round-trip tests).
8. **Comprehension gate (subjective):** per the binding callout — e.g. *"Google returns the polyline
   already encoded but elevation as raw floats; what one consequence does that have for where the encoder
   lives, and what pins the TS encoder to the Rust decoder?"* (Not: "what does `v >>>= 5` do.")

---

## Handoff to hills.md — the consumer integration (specified here, **landed by hills**)

This is the precise interface `hills.md` plugs the decoded vector into. It is **not implemented in this
RFC** — see §Relationship to hills.md for why (it is blocked on hills' data model, and would otherwise be
an inert stub).

- **Signature:** `pub fn from_polyline(encoded: &str, encoded_elevation: Option<String>) -> Engine`.
  `Option<String>` exports more cleanly through `wasm-bindgen` than `Option<&str>`; a JS one-arg call
  passes `undefined` → `None` → **flat road, byte-identical to today** (backward compat).
- **Dedupe-alignment invariant (the consumer's chief hazard).** `decode_elevation` yields one elevation
  per **pre-dedupe** polyline vertex (`N`), but `dedupe(project_enu(...))` collapses coincident points to
  `M ≤ N`. Elevations are indexed by *original* vertex, so **dedupe must drop `elev[i]` in lockstep when
  it drops `point[i]`** (e.g. dedupe over zipped `(point, elev)` pairs). Misalign them and grades attach
  to the wrong edges. This invariant is the load-bearing reason from_polyline integration belongs with
  the importer, not in the pure codec.
- **Grade derivation** (in `xz_to_segments`, gaining the elevation array): per edge
  `grade_i = (elev[i+1] − elev[i]) / L_i` (rise / run). Telescopes to net rise like the heading sum — so
  the absolute offset `decode_elevation` carries cancels, confirming "absolute out" is harmless.
- **Data-model dependency:** `grade` must exist on `TrackSegment` (hills ST1) and be *read* by
  `integrate_track`'s `y` accumulator (hills ST1) for any of this to move the road. Until then there is
  nowhere to put the decoded vector.

---

## Relationship to hills.md

`hills.md` (proposed) is the umbrella "render real elevation" RFC. Its **§4** sketches this
exact channel and its **ST4** bundles "elevation encoding/decoding + importer grade." This RFC **extracts
and sharpens that codec** into a standalone, independently-testable unit, and **adds the producer script**
that hills only gestured at (hills §4 imagined an offline Rust `#[cfg(test)]` helper; here the producer is
a real TS script paralleling `encoded-polyline.mts`).

**Why the cut is at the codec, not at `from_polyline`.** The decoded `Vec<f32>`'s only consumer is grade
→ `y`, and `y` is integrated by hills ST1's `integrate_track` change. A `from_polyline` that decodes
elevation today has **nowhere to put it** (no `TrackSegment.grade`, no `TrackPoint.center.y` use), and
deriving `grade` without hills' integrator leaves it **populated but unread — the road stays flat**. That
is the same stub the §7 / no-stub rules forbid, relocated one layer down. So the honest dependency is:
**hills §4/ST4 depend *on* this RFC**; this RFC depends on nothing. This mirrors the
`project-in-shader` / `static-track-buffer` split (`feedback_split_coupled_rfc_dissolves_blocker.md`):
when the stated objective (encoding) is narrower than the surrounding feature (rendering hills),
splitting at the true seam dissolves the coupling.

This RFC does **not** edit `hills.md`. OQ #1's **scope** is decided (**codec-only**); its still-open
sub-part is whether, on accepting this, hills §4/ST4 should be trimmed to "consume `decode_elevation`
(see `encoded-elevation.md`)" — a proposal awaiting Tiger, not a unilateral re-cut of his RFC.

---

## Encoding alternatives considered

A primary-source survey (2026-06-08; full cited report:
`.claude/research/encoded-elevation-encoding-survey-20260608.md`) pressure-tested this scheme against the
geospatial-encoding and integer/float-compression state of the art. **Verdict: KEEP.** The chosen pipeline
(quantise → delta → zig-zag → varint) is the industry-standard core — independently witnessed by **TWKB**
(its Z/elevation dimension is *exactly* this, over raw LEB128 instead of the 5-bit-ASCII alphabet),
**Mapbox Vector Tiles**, **Cesium quantized-mesh**, and **TopoJSON**. Nothing beats it at this channel's
scale (~240 points / a few hundred bytes), where per-array fixed overhead and decoder complexity dominate
any ratio win.

| Candidate | Verdict at ~240 pts / ~400 B | Why |
|---|---|---|
| **raw 7-bit LEB128** (the TWKB alphabet) | **reject** | ~1.4× denser pre-base64, but raw bytes ⇒ re-need base64 to embed in TS source, netting only ~5 % over the free "drop base64" lever — while forking a **second varint codec** (`read_varint` is 5-bit-hardwired: `& 0x1f` / `shift += 5` / `− 63`). Fails the DRY / decode-simplicity constraint (§20, §8). |
| FastPFor / Simple8b / Stream-VByte | lose | large-array SIMD compressors; break-even is *thousands* of ints; per-block fixed overhead + lost `read_varint` reuse at 240 |
| Elias-Fano / Roaring | disqualified | need monotone input / are set-membership structures — neither matches a signed-delta sequence |
| entropy coding (Huffman / range / ANS) | dominated | a stored table/model costs more than it saves on 240 deltas; adaptive coders add a stateful decoder (no-libs). varint already approximates this table-free |
| Gorilla / Chimp (time-series) | disqualified | delta-of-delta needs a *regular* abscissa (our vertices are irregular); XOR-float acts on float64 bit-patterns (we ship integers) |
| gzip / zstd / brotli / xz | lose + disqualified | 3 of 4 produce *larger* output on a ~244 B varint payload; all add a forbidden decoder dependency |

**The only real size levers are two codec-free knobs (both keep `read_varint`), and neither matters at the
current scale** — recorded here for if the channel ever grows (much longer routes):

- **Drop the base64 wrapper** (OQ #5 → **base64 kept**; lever not taken): ≈ −25 % (less a ~3 % backslash-escape), at the cost of a
  quoted (non-template) source literal + an escape step.
- **Metre instead of decimetre quantisation** (OQ #6 → **decimetre kept**; lever not taken): ≈ −9 % (gentle) to −39 % (steep), losing nothing
  physically real (decimetre is already hundreds× below the source DEM's accuracy floor), at the cost of
  re-deriving the conformance vector (`[0,4.4,4.4,2.0] ↔ "?wA?n@"` → `[0,4,4,2] ↔ "?G?B"`).

They **stack** (both keep the 5-bit codec) → up to ~2× on a graded route with zero new codec. **Raw LEB128
is *not* one of the levers** — its only gain over "drop base64" is ~5 %, for a second codec. The prior
session log's "raw LEB128 ≈ 2× tighter" mis-accounted this: the 2× needs *both* LEB128 *and* dropping
base64, but LEB128's raw bytes force base64 back on, so the levers are substitutes, not multipliers, in-source.

---

## Requirements

### Functional

- [ ] `decode_elevation(&str) -> Vec<f32>` decodes a decimetre delta+zig-zag+varint channel to absolute
      metres, reusing `read_varint`/`zigzag`; truncation-safe; `""` → `[]`.
- [ ] `encoded-elevation.mts` fetches per-vertex elevations (positional `locations`, Mode 1) and prints
      the encoded channel; `encodeElevation` is the exact inverse of `decode_elevation`.
- [ ] The producer **batches** routes > 512 pts: `decode` (`@googlemaps/polyline-codec`) → `chunk` ≤ 512
      → per-chunk request → concat, preserving 1:1 vertex alignment.
- [ ] A single conformance vector (`[0.0,4.4,4.4,2.0]` ↔ `"?wA?n@"`) is asserted on **both** sides.
- [ ] Decoder round-trips within **0.05 m** over profiles with negative, zero, and multi-chunk deltas.

### Non-functional

- [ ] **No new runtime libraries** (architecture perf goal). WASM gains no deps; the **web runtime**
      bundle is untouched. The producer's official-SDK devDeps (`@googlemaps/google-maps-services-js` +
      `@googlemaps/polyline-codec`) are **build-time** dependencies on `apps/web` — the "no new JS libs"
      rule targets the web runtime, not an offline build script, so it does not violate the perf goal (and
      mirrors the polyline sibling's `@googlemaps/routing`).
- [ ] **Fail loud, never silent** (§7): decode never panics on the build-time-baked input (truncation →
      drop); the producer throws on Elevation-API error and on conformance drift. (Adversarial-input
      hardening is a non-goal — see Threat model.)
- [ ] **DRY** (§20): the per-point codec is `read_varint`/`zigzag`, reused — not re-spelled.
- [ ] **Behind a seam** (§8): `decode_elevation` is a pure function fully covered by `cargo test`; the
      decode path (conformance + round-trip + truncation) is the one most tested.
- [ ] Backward compatible: nothing in this RFC changes `from_polyline`'s current single-arg behaviour.

---

## Non-goals

- **`from_polyline` integration, grade derivation, `y` integration, camera ride, rendering.** Specified
  in §Handoff; owned by `hills.md` (blocked on its data model).
- **A shipped Rust encoder.** The crate ships only the decoder (mirroring the polyline). The Rust
  `encode_elevation` is `#[cfg(test)]`-only, for round-tripping the decoder.
- **Resampling a sampled elevation profile onto vertices.** The producer uses the vertex-aligned
  positional form by construction (OQ #4 → Mode 1); `path=…&samples=N` (equidistant) is out of scope.
- **Smooth vertical curves / sub-vertex elevation.** The channel is one value per polyline vertex; what
  the engine does *between* vertices (constant grade, future `GradeRamp`) is hills' concern.

---

## Open Questions

1. **Scope boundary (resolve before `accepted`).** Default/recommended: **codec-only** (this RFC as
   written — independent, unblocked, stub-free). Alternative: pull `from_polyline` + grade derivation in
   here, which **re-cuts `hills.md`** (moves its ST1 `grade` field + ST4 + §4) and makes this RFC
   *blocked on* hills' `integrate_track` change. If codec-only is chosen: should hills §4/ST4 be trimmed
   to "consume `decode_elevation`"? (Proposal only — won't touch hills without your say.)
  - **Answer**: **codec-only**
2. **Producer home.** `encoded-polyline.mts` lived in `.claude/resources/scripts/` (a docs/reference
   tree). Pin the canonical home for `encoded-elevation.mts` (and whether to add a `package.json` runner
   script) before Phase 2.
  - **Answer**: `apps/web/` package. -> `scripts/` folder , wires with `packages.json` command.
3. **Long-polyline batching.** Leave the per-request cap as a documented limit, or batch large routes in
   the producer?
  - **Answer**: Batching included. (Option B — decode via `@googlemaps/polyline-codec` → `chunk` ≤512 → concat, preserving 1:1 alignment; see §4.)
4. **Sampled vs vertex-aligned source.** If only `path=…&samples=N` elevation is ever needed (not
   positional `locations`), where does the resample-onto-vertices step live — producer, or a consumer
   stage? (Same OQ hills §4 raised; a non-issue for this RFC's positional producer.)
  - **Answer**: **Mode 1** (positional, vertex-aligned). Sampled mode returns heights at *even*
    arc-length intervals that miss our *uneven* vertices, forcing a per-vertex resample for no gain. Out
    of scope; if ever needed, resample producer-side. (Batching keeps Mode 1 — it sends decoded
    coordinate arrays, one result per vertex.)
5. **Output form / transport wrapper (a −25 % size lever, not "minor").** `encoded-polyline.mts` prints the
   **raw** string (manual `btoa` before pasting into `page.tsx`). Printing **raw** (no base64) makes the
   channel ≈ **25 % smaller** than a `btoa`-wrapped string — but the `+63` alphabet spans ASCII 63–126,
   which includes `\` (and backtick), so a raw channel must live in a **double-quoted** (not template)
   literal with a backslash-escape step (~3 % of bytes). Base64 is simpler (uniform alphabet, no escaping);
   raw is smaller. Immaterial at a few hundred bytes (§Encoding alternatives considered). Default: mirror
   the polyline (base64) until size matters.
 - **Answer**: Agreed, mirror the polyline (base64) until size matters.
6. **Quantisation granularity (decimetre vs metre — a −9 to −39 % size lever).** The wire format fixes
   **decimetre** (`×1e1`). The source DEM (SRTM-class: int16 *metre* grid, ≤10 m relative accuracy) is
   coarser than that, so decimetre's extra precision is provably unused, and **metre** (`×1e0`) would lose
   nothing physically real while shrinking the channel ≈ 9 % (gentle terrain) to ≈ 39 % (steep) — raising
   the varint 1-char ceiling from 1.5 m to 15 m so nearly every step fits one byte (terrain-independent
   ~1 B/point). Cost: the cross-language conformance vector changes
   (`[0,4.4,4.4,2.0] ↔ "?wA?n@"` → `[0,4,4,2] ↔ "?G?B"`). Keep decimetre (headroom for a future finer DEM),
   or switch to metre? Immaterial at the current scale; see §Encoding alternatives considered.
  - **Answer**: **decimetre** is fine, given we both never seen elevation in action. So let's play safe with **decimetre** granularity.
7. **ANSWERED (see §1b "Anatomy of an encoded character").** Tiger: As per `0x20 continuation bit`. Is it
   a bit that tells there are **5** points following after? If so, why **5**? And is the continuation bit
   actually required, since length can be inferred from the `encodedPolyline` length?
   - **No to both framings.** `0x20` is a per-*number* flag ("one more chunk of THIS integer follows"),
     not a point count; the **5** is data-bits-per-char = `6 printable-bits − 1 continuation-bit`, unrelated
     to points. The bit **is** required: string length gives total bytes, not the per-number boundaries —
     and varints are **variable-width**, so without a self-delimiting end-marker the flat char run can't be
     split back into numbers. Full derivation + worked example in **§1b**.
---

## Constraints

- **Fail loud, not silent** (`PRINCIPLES.md §7`). Truncation-safe decode (`read_varint` → `None` → drop,
  never index past the buffer); producer throws on API error / conformance drift.
- **DRY — name the combination** (`§20`). Reuse `read_varint`/`zigzag`; never re-spell the varint loop.
- **Test behind a seam** (`§8`). `decode_elevation` is pure and `cargo test`-covered; the decode of the
  build-time-baked input carries the conformance + round-trip + truncation gates.
- **No new runtime libraries** (`feedback_architecture_performance_goal.md`). Two **build-time** producer
  devDeps (`@googlemaps/google-maps-services-js` + `@googlemaps/polyline-codec`); no WASM / web-runtime
  deps.
- **T5 gate scope (binding).** The comprehension question must target the channel architecture / contract
  / invariants — **never** the per-point bit mechanics (a settled, inherited, objectively-tested
  primitive). See the Implementation Plan callout. This is Core Principle 2 on the *new* surface only.
- **ASCII for data-flow** (`feedback_ascii_visualization.md`). The asymmetry diagram (§Context) is the
  spatial/data-flow explanation; verify its arrows before extending.
- **Backward compatibility.** This RFC changes no existing public behaviour; `from_polyline(encoded)`
  stays single-arg until hills lands the optional channel.

---

## Sub-tasks

<!-- Phase 1 and Phase 2 above carry the full code (§3 decode_elevation, §4 producer, §2 conformance
     vector). The test suites — both sides, plus the `#[cfg(test)] encode_elevation` round-trip
     helper — now live in §Unit Tests (DRY: one home for the test code). -->

The full test code lives in **§Unit Tests — the self-describing test gate (TDD)** above: the Rust
**consumer** suite (`tests/polyline_test.rs`) carries the `#[cfg(test)] encode_elevation` inverse used
by the round-trip property, and the TypeScript **producer** suite (`encoded-elevation.test.mts`)
carries its mirror — both pinned to the single conformance fixture (§2).

### S1 — Relocate the TS producer scripts into `apps/web` (Phase-2 prerequisite) — ✓ DONE 2026-06-09

The producer is **TypeScript**, so its home is the **TS/JS workspace**, `apps/web` (a Next app,
`"type": "module"`, bun-runnable) — **not** `.claude/resources/` (a docs/reference tree) and **not** the
`wasm-engine` **Rust** crate. This sub-task establishes that home so the new `encoded-elevation.mts`
(Phase 2 §4) lands next to the sibling it composes with.

1. **Move** `.claude/resources/scripts/encoded-polyline.mts` → `apps/web/scripts/` (one canonical copy —
   there is no fork; `packages/wasm-engine/src/scripts/` never existed, and the prior "also copied" note
   was removed as misleading). Then author Phase 2's `encoded-elevation.mts` in the **same** directory.
2. **Install the producer SDKs into `apps/web`** (build-time devDeps): `bun add -d
   @googlemaps/google-maps-services-js @googlemaps/polyline-codec` for the elevation script (Elevation
   client + `decode` for batching), and `@googlemaps/routing` for the relocated polyline script (whose
   runner was aspirational only because that dep was never installed — the move + install makes both
   runnable). `apps/web` runs `.mts` natively under bun, so each then runs as
   `bun run apps/web/<dir>/<script>.mts "<args>"`.
3. **Re-point references** to the new path once pinned: §The producer sibling, Phase 2 step 5, the
   §References table.
4. **OQ #2 — resolved.** Home is `apps/web/scripts/`, and a `package.json` runner script **is** wanted
   (Tiger's answer). Add e.g. `"elevation": "bun run scripts/encoded-elevation.mts"` (and a sibling
   `"polyline"`) to `apps/web/package.json`.

---

## References

| Topic | File / URL |
|-------|-----------|
| Producer sibling (the structural template) | `apps/web/scripts/encoded-polyline.mts` |
| Reused decode primitives (`read_varint`, `zigzag`, `decode`) | `packages/wasm-engine/src/polyline.rs` |
| Decoder test idiom (golden vectors, truncation regression, test-only helpers) | `packages/wasm-engine/tests/polyline_test.rs` |
| The consumer this RFC unblocks (channel §4, ST4, ST5) | `.claude/tasks/hills.md` |
| Encoding-efficiency survey — KEEP verdict + the lever accounting folded above | `.claude/research/encoded-elevation-encoding-survey-20260608.md` |
| Horizontal importer pipeline (grade threads through `xz_to_segments`) | `.claude/tasks/polyline-to-track.md` |
| Google Elevation API (positional `locations` → per-vertex array; 512-pt request cap) | https://developers.google.com/maps/documentation/elevation/requests-elevation |
| Producer SDKs — Elevation client · polyline `decode` for batching | `@googlemaps/google-maps-services-js` · `@googlemaps/polyline-codec` |
| Google polyline algorithm (the codec we mirror) | https://developers.google.com/maps/documentation/utilities/polylinealgorithm |
| Split a coupled RFC at the true seam | `memory/feedback_split_coupled_rfc_dissolves_blocker.md` |
| Fail-loud (§7) · DRY (§20) · seam (§8) | `PRINCIPLES.md` |
| No higher-level library (perf goal) | `memory/feedback_architecture_performance_goal.md` |
| ASCII diagram requirement | `memory/feedback_ascii_visualization.md` |
| RFC lifecycle FSM / the T5 dual gate | `CLAUDE.md` § "SDLC & RFC Lifecycle" |
