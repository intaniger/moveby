# Research — Is there a more efficient geospatial 1-D array encoding than `encoded-elevation.md`'s scheme?

**Date:** 2026-06-08 · **Subject:** the elevation-channel wire format in `.claude/tasks/encoded-elevation.md`
**Method:** 5-angle primary-source fan-out (free-text subagents — *not* the schema-forced `/deep-research`
workflow, which loop-failed on this exact question on 2026-06-08; see
`memory/feedback_pivot_when_workflow_agent_loops_on_structured_output.md`) + my own in-repo verification
and bit-accounting. **Status:** research only — proposes RFC actions, edits nothing.

> **This is the deeper, sourced re-examination of the prior verdict.** The same question was researched
> inline on 2026-06-08 (verdict **KEEP**, levers "~2× LEB128 + per-run-grade," Gorilla refuted) but that
> verdict only ever lived in a session log and was never landed. This pass confirms KEEP **and corrects
> the prior lever accounting** (the "~2×" conflated two levers and named the wrong one as the win).

---

## Verdict (TL;DR)

**KEEP the encoding. It is the geospatial-industry-standard core, and nothing beats it at this scale.**

The baseline — *decimetre-quantize → delta-from-previous → zig-zag → varint* — is the **exact technique**
every geospatial coordinate/elevation format converges on (TWKB, Mapbox Vector Tiles, Cesium
quantized-mesh, TopoJSON). There is no cleverer *transform* to adopt; this **is** the transform. Every
"state-of-the-art" integer/float compressor a naïve search surfaces (FastPFor, Simple8b, Gorilla, Chimp,
zstd/brotli) **loses at a few hundred bytes** — their fixed per-array overhead, decoder complexity, and
mandatory library dependency dominate any ratio win on a payload this small.

**The honest meta-point: at this scale, size barely matters.** The channel is ~240 vertices ≈ a few
hundred bytes, dwarfed by the WASM binary the page already loads. **Do not optimize it now.** The two
real size levers below exist for *if the channel ever grows* (much longer routes) — and crucially, the
right ones are **codec-free knobs**, not a fancier coder:

| Lever | Saving vs current | Cost | Keeps `read_varint`? |
|---|---|---|---|
| **B — drop the base64 wrapper** (resolve RFC Open Q #5 → *raw*) | **≈ −25%** (less a ~3% `\`-escape) | a producer escape step + a quoted (non-template) literal | ✅ yes — zero codec change |
| **Metre quantization** instead of decimetre (NEW — RFC doesn't weigh it) | **≈ −9% (gentle) to −39% (steep)** | edits the conformance vector; spends precision headroom | ✅ yes — one constant (`1e-1`→`1e0`) |
| ~~A — switch to raw 7-bit LEB128~~ | ~~≈ −29%, but only ≈ −5% over Lever B~~ | **a 2nd varint codec** (loses `read_varint` reuse) | ❌ **no — reject** |

Levers **B + metre stack** (both keep the 5-bit codec) → up to ~2× on a graded route with **zero new
codec**. **Reject Lever A (LEB128):** it buys ~5% over the free Lever B while forking a second varint
decoder — failing the RFC's first-class decode-simplicity/DRY constraint for a marginal, data-dependent
payoff.

---

## 1 · The question, framed at the real scale

The artifact: a 1-D array of ~240 signed elevation values, transmitted alongside a Google-encoded
lat/lng polyline. The baseline to beat (`encoded-elevation.md` §1, verified against `polyline.rs`):

```
per point:  decimetre-quantize (×10, round to int) → delta from previous (first from 0)
          → zig-zag  (n<<1)^(n>>63)  → Google-polyline varint (5 data bits/char, 0x20 continuation, +63→ASCII)
whole string then base64-wrapped to embed safely in TypeScript source.
decoder reuses the SHIPPED read_varint + zigzag primitives (polyline.rs:17,32) — DRY/decode-simplicity is a FIRST-CLASS value.
```

**Three hard constraints judge every alternative — and they, not raw ratio, decide the answer:**
1. **Scale is tiny** (~240 pts / few hundred bytes). Per-array fixed overhead and decoder complexity
   dominate the ratio here; a method that wins on a million values routinely *loses* on 400 bytes.
   Generic large-array benchmarks are the wrong metric.
2. **No new runtime libraries** (`feedback_architecture_performance_goal.md`) — a method needing a
   third-party decoder is disqualified for production.
3. **Decode simplicity + reuse of the existing `read_varint`/`zigzag`** is a first-class value, not a
   tiebreaker.

---

## 2 · The baseline IS the industry-standard core (4 independent witnesses)

Every established geospatial format that compresses a coordinate or elevation array reaches for the
**same** quantize→delta→zig-zag→varint pipeline. The baseline is not missing a trick; it implements the
consensus trick. The **only** axis on which the standards differ is the *output alphabet*.

| Standard | What it does | Same as baseline? | Source |
|---|---|---|---|
| **TWKB** (Tiny WKB) — *the* prior art | X, Y **and Z (elevation)**: scale→delta→zig-zag `(n<<1)^(n>>31)`→**raw LEB128** (7 bits/byte). Independent per-axis precision (incl. negative/coarser). | **Yes — baseline *minus* the 5-bit-ASCII layer.** | [TWKB spec](https://github.com/TWKB/Specification/blob/master/twkb.md) |
| **Mapbox Vector Tiles** (MVT) | Geometry = packed `uint32` LEB128 varints; params zig-zag `(value<<1)^(value>>31)`, delta vs a cursor. No Z dimension. | Yes (same family); but tile-grid only, no elevation. | [MVT 2.1 spec](https://github.com/mapbox/vector-tile-spec/blob/master/2.1/README.md) |
| **Cesium quantized-mesh** | Vertex heights = running sum of **zig-zag deltas**: `height += zigZagDecode(buf[i])`; but **fixed 16-bit** values, not varint. | Yes on the transform; *less* compact than varint for small deltas (flat 2 B/value). | [quantized-mesh spec](https://github.com/CesiumGS/quantized-mesh) |
| **TopoJSON** | `transform:{scale,translate}` quantize + delta arcs — but stored as **JSON text numbers**, not packed. | Yes on the front-end; abandons the compact back-end (text ≫ varint). | [TopoJSON spec](https://github.com/topojson/topojson-specification/blob/master/README.md) |

**Takeaway.** The single most useful prior art is **TWKB**: it is *exactly* the baseline with raw 7-bit
LEB128 instead of Google's 5-bit ASCII. That difference is the whole Lever-A/Lever-B story in §4. Cesium
quantized-mesh independently confirms delta+zig-zag is the right move for *heights specifically*, and is
*less* compact than the baseline's varint for a smooth profile. **There is no separate, more-compact 1-D
elevation codec to adopt** — the field reuses coordinate-array machinery, which the baseline already does.

> *Negative-finding honesty:* "no better elevation-specific 1-D standard exists" is well-supported by what
> the geospatial standards surface, but a negative is not exhaustively provable — read it as "nothing
> better surfaced from primary standards," not a closed proof.

---

## 3 · The candidate landscape, each judged AT THIS SCALE

Everything a "most efficient integer/float encoding" search surfaces, and why it loses on ~400 bytes:

| Family / method | What it is | Verdict at ~240 pts / ~400 B | Why |
|---|---|---|---|
| **Raw LEB128 / TWKB alphabet** | 7 data bits/byte vs Google's 5 | **Marginal — see §4; reject** | ~1.4× denser pre-base64, but needs a 2nd codec and the win mostly cancels post-base64 |
| **FastPFor / PForDelta / SIMD-BP128** | 128-int blocks, bit-pack + patched exceptions | **Loses** | Designed for *thousands*; 4 B/block + 8 B/page overhead, pads 242→256; break-even is thousands, not hundreds ([Lemire & Boytsov, arXiv:1209.2137](https://arxiv.org/abs/1209.2137)) |
| **Simple8b / Simple9/16** | pack N ints per 64-bit word + selector | **Loses (no win)** | Overhead is scale-invariant (no length penalty) but ratio ≈ varint, and it adds a selector-dispatch decoder + drops `read_varint` reuse |
| **Fixed-width bit-packing** | one max-width `b`, pack all deltas | **Data-dependent; fragile** | The *only* method that can beat varint on size (~15–37%) — but a single steep delta widens all 240 values; loses byte-alignment + `read_varint`. Decided by the delta histogram, **not** N |
| **Elias-Fano** | monotone-sequence coder | **Disqualified** | Needs monotone input; signed elevation deltas (and the up-and-down cumulative profile) are non-monotone ([Mallia](https://www.antoniomallia.it/sorted-integers-compression-with-elias-fano-encoding.html)) |
| **Roaring bitmaps** | compressed *set* membership | **Disqualified** | Wrong data model (sets/large cardinalities), explicitly distinct from delta-encoded sequences ([roaringbitmap.org](https://roaringbitmap.org/)) |
| **Group Varint / Stream VByte / PrefixVarint** | SIMD bulk-decode varint variants | **Loses** | ≥1 B/value (ties Google on small deltas) + per-group control bytes; raw bytes ⇒ re-incur base64; new SIMD codec. "Billions/sec" is moot for 240 one-shot values ([Stream VByte, Lemire](https://lemire.me/blog/2017/09/27/stream-vbyte-breaking-new-speed-records-for-integer-compression/)) |
| **Entropy coding** (Huffman / range / ANS) | model the delta distribution down to its Shannon floor | **Dominated** | The *theoretical* floor — but unreachable cheaply here: a static Huffman/range table costs more (stored table + the values) than it saves on ~240 deltas, and an adaptive coder adds a stateful decoder, violating no-libs + decode-simplicity. varint is already a fixed, table-free approximation of this. |
| **Gorilla / Chimp / Patas / FPC / ALP** | XOR-float + delta-of-delta time-series | **Disqualified — two kills** | See §5 |
| **gzip / zstd / brotli / xz** | general-purpose compressors | **Loses + disqualified** | See §6 |

**The recurring lesson:** these are *large-array* tools. Their wins amortize fixed overhead across
thousands of values and exploit SIMD throughput that a one-time decode of 240 values at page load never
needs. At a few hundred bytes the overhead **is** the payload.

---

## 4 · The size-lever accounting — the heart of it (corrects the prior "~2×")

Let **G** = payload bytes of the current Google-5-bit encoding (before base64). The current deployed form
is `G` bytes then base64-wrapped → **1.333·G** chars in source. Three options, measured against that:

| Option | In-source size | vs current | Achievable in TS source? |
|---|---|---|---|
| **Current** — Google-5-bit + base64 | `1.333·G` | — | yes (today) |
| **A** — raw LEB128 + base64 | `(5/7)·G · 4/3 = 0.952·G` | **≈ −29% (1.4×)** | yes (raw bytes ⇒ must base64) |
| **B** — Google-5-bit, **drop base64** | `1.0·G` | **≈ −25% (1.33×)** | yes — with `\`-escaping in a quoted literal |
| **C** — raw LEB128, no base64 | `(5/7)·G = 0.714·G` | ≈ −47% (1.87×) | **no** — raw bytes can't embed in source |

**This corrects the prior session log (and my own pre-research assumption).** The "~2×" was
`1.4 (LEB packing) × 1.333 (drop base64) ≈ 1.87` — but that is **Option C, which is unreachable
in-source**: raw LEB128 emits arbitrary bytes (0–255, incl. NUL/newline/quote) that cannot live in a TS
string literal, so it *forces base64 back on*, collapsing C→A. The two levers are **multiplicative only
if you also abandon source-embedding** (e.g. fetch the channel as a binary asset — a larger architectural
change, out of scope).

**Among the in-source-reachable options, A and B give nearly the same saving (−29% vs −25%), so the
deciding factor is cost, and B wins decisively:**
- **B (drop base64) is free** — `read_varint`/`zigzag` untouched (verified: `polyline.rs:17,32`). The
  base64 wrapper exists only to survive the TS *template literal* (`encoded-elevation.md` §Context). The
  `+63` output is already printable ASCII (range 63–126); in a **double-quoted** literal only `\` (value
  92, a *last* chunk = 29) needs escaping — ~3% of bytes — and backtick (96) is irrelevant outside a
  template literal. Net ≈ **−25% less ~3% ≈ −23%**, codec-free. *Tradeoff (name it, per Principle 1):*
  base64 is simpler (no escaping, uniform alphabet); raw is smaller but needs the escape pass + a
  non-template literal.
- **A (LEB128) costs a second codec.** `read_varint` is hardwired to 5-bit (`& 0x1f`, `shift += 5`,
  `- 63`, `b < 32`); a 7-bit reader (`& 0x7f`, `shift += 7`, `0x80`, no `−63`) cannot reuse it. You'd ship
  **two** varint formats in one crate for ~5% over the free Lever B. **Reject.**

> *Transport footnote (completeness):* a denser **Ascii85/base85** text wrapper (≈ ×5/4 expansion vs
> base64's ×4/3) would shave Option A's re-incurred wrapper tax — but it needs its own encode/decode pair
> (another codec) and doesn't touch the verdict, so it's dominated for the same reason as Lever A.

**The asymptotic caveat that further sinks Lever A:** the `7/5 = 1.4×` is the *large-delta* asymptote. For
the **common small delta** (zig-zag ≤ 31, i.e. |Δ| ≤ 1.5 m) **both** Google and LEB128 use exactly **1
byte** — *zero* LEB advantage. LEB only wins in the 6–7-bit (|Δ| 1.6–6.4 m) and 11–14-bit bands. So on a
gentle road Lever A approaches **no win at all**; on a graded mountain road (~110 m vertex spacing × 2–6%
grade → 2.2–6.6 m steps, squarely in the 6–7-bit band) it does save ~1 B/point pre-base64 — but base64
then claws most of it back to the ~5% margin over B.

| zig-zag | payload bits | example \|Δ\| (decimetre) | Google chars | LEB128 bytes |
|---|---|---|---|---|
| 0–31 | ≤5 | ≤ 1.5 m | **1** | **1** (tie) |
| 32–127 | 6–7 | 1.6–6.4 m | 2 | **1** (LEB −1) |
| 128–1023 | 8–10 | 6.5–51 m | 2 | 2 (tie) |
| 1024–16383 | 11–14 | 51–819 m | 3 | **2** (LEB −1) |

---

## 5 · Gorilla / delta-of-delta — prior refutation re-confirmed and sharpened

The 2026-06-08 pass refuted Gorilla ("needs regular sampling"). **Confirmed against the primary paper, and
it is sharper than that: Gorilla is two independent techniques, and each dies for its own reason.**

- **Kill #1 — delta-of-delta (the *timestamp* half):** its headline win is the single-`0`-bit case when
  the inter-sample interval is unchanged. The paper: *"about 96% of all time stamps can be compressed to a
  single bit, because 96% … occur at regular intervals, such that the delta of deltas is zero."* The
  elevation channel **has no abscissa stream at all** (positions come from the polyline), and even
  second-differencing the elevations needs `grade × edge-length` constant — but vertices are **irregularly
  spaced** (Δelev = grade × variable edge length), so the zero-bit case never fires. *(Gorilla VLDB 2015
  PDF was unreachable; quote corroborated across two independent sources incl. [the Morning Paper
  review](https://blog.acolyer.org/2016/05/03/gorilla-a-fast-scalable-in-memory-time-series-database/); canonical [VLDB PDF](https://www.vldb.org/pvldb/vol8/p1816-teller.pdf).)*
- **Kill #2 — XOR-float (the *value* half: Gorilla-values, Chimp, Patas, FPC, ALP):** operates on raw
  **IEEE-754 float64 bit patterns**. Our wire carries **integers** (already decimetre-quantized). Feeding
  these schemes would mean *reverting* the quantization back to float64 and shipping their decoder —
  strictly worse on size *and* the no-libs rule. Category error before scale even matters. ([Chimp, VLDB
  2022](https://www.vldb.org/pvldb/vol15/p3058-liakos.pdf).)

The baseline's delta→zig-zag→varint **already is** the integer-domain analogue of what Gorilla does for
floats — small successive differences → few bytes — without any float machinery.

---

## 6 · General-purpose compressors — refuted at this scale, twice over

**Disqualifier (decisive regardless of bytes):** gzip/zstd/brotli/xz each require shipping a
**decompressor** into the runtime — forbidden by the no-new-libs rule, and contrary to decode-simplicity.

**And they don't even help on the bytes.** Primary fixed overheads make this near-inevitable on a few
hundred bytes: gzip carries an **18-byte** fixed header+trailer ([RFC 1952](https://www.rfc-editor.org/rfc/rfc1952)) — ~7% of a 244-byte payload before
any compression; zstd emits a `Raw_Block` (= 3-byte header + the *uncompressed* payload) when data is
incompressible, so output can *exceed* input ([RFC 8878](https://datatracker.ietf.org/doc/html/rfc8878)). An illustrative measurement (research pass, on a
representative 244-byte northern-Thailand mountain-road varint channel) confirms the structural argument:

| Codec | Output vs 244 B raw |
|---|---|
| **brotli -q11** | −10 B (−4%) — *only* winner, for a full decoder dep |
| **zstd -19** | **+13 B (larger)** |
| **gzip -9** | **+19 B (larger)** |
| **xz -9** | **+60 B (larger)** |

The payload is already entropy-dense varints — there is essentially nothing to squeeze. *(Measurement is
payload-dependent and was produced by a subagent, not re-run here; the load-bearing claim is the primary
header-overhead + dependency disqualifier, which is robust.)*

---

## 7 · Quantization: decimetre vs metre (a NEW, actionable finding)

The RFC bakes in **decimetre** (`×1e1`) without weighing **metre** (`×1e0`). The source data makes metre a
live, defensible alternative:

- **SRTM stores elevation as signed int16 in whole metres** (1 m native grid) with **≤10 m relative
  accuracy** (LE90) ([OSM SRTM](https://wiki.openstreetmap.org/wiki/SRTM)); Google's Elevation API is
  SRTM-class. So **decimetre is already ~10–35× finer than the source's own grid and ~hundreds× below its
  accuracy floor** — generous, not necessary. Every bit below ~1 m encodes interpolation artifacts, not
  terrain.
- **Metre quantization loses nothing physically real** (its 0.5 m max round-trip error is still ~20–35×
  below the 10 m DEM relative-accuracy floor) and **saves ≈ 9% (gentle) to ≈ 39% (steep) of the channel**
  — by raising the varint 1-char ceiling from **1.5 m** (decimetre) to **15 m** (metre), so nearly every
  adjacent-vertex step collapses to **1 byte/point**, terrain-independent. *(Mechanism is the 1-char
  boundary, not the prompt's loose "halves the deltas".)*
- **Cost:** one constant (`1e-1`→`1e0`) in `decode_elevation` + its producer inverse — but it **touches
  the cross-language conformance vector**: `[0.0, 4.4, 4.4, 2.0] ↔ "?wA?n@"` (decimetre) becomes
  `[0, 4, 4, 2] ↔ "?G?B"` (metre — verified: deltas `[0,4,0,−2]` → zig-zag `[0,8,0,3]` → `"?G?B"`,
  round-trips). The 4.4 m → 4 m snap is a 0.4 m loss, ≪ the 10 m DEM floor.

This is the cleanest *new* result the RFC's own reasoning didn't have: decimetre's extra precision is
**provably unused**, and spending it buys terrain-dependent bloat.

---

## 8 · Recommendation → concrete RFC actions (proposals — Tiger decides)

1. **KEEP the encoding unchanged.** It is domain-optimal; do not adopt LEB128, FastPFor, Simple8b,
   Gorilla/Chimp, or a general-purpose compressor. Add a short **"Encoding alternatives considered"**
   subsection to `encoded-elevation.md` (the §2/§3 tables above), so the next pass doesn't re-tread this.
2. **Sharpen RFC Open Q #5 (raw vs base64) into a size decision:** choosing *raw* output is **Lever B**,
   ≈ −25% (less a ~3% `\`-escape), codec-free — but requires the channel live in a quoted (non-template)
   literal with a backslash-escape step. *Recommendation:* note it as the dominant codec-free lever, but
   **don't act at the current few-hundred-byte scale** — the simplicity of base64 likely wins until the
   channel is large.
3. **Add a NEW Open Question: decimetre vs metre quantization** (§7). It's a free ≈ −9–39% lever that
   loses nothing physically real, at the cost of the conformance-vector edit. Tie it to "how long can a
   route get" — at 240 pts it's immaterial; for much longer routes it (with Lever B) gives ~2× codec-free.
4. **Lever A (LEB128) is explicitly rejected** in the doc — record *why* (second varint codec for ~5%
   over the free Lever B; loses `read_varint` reuse), so it isn't re-proposed.

**Bottom line for the decision:** the encoding is right; the only honest size story is two **codec-free**
knobs (transport + quantization) that don't matter yet. The RFC's instinct — "compactness is irrelevant
vs decode-simplicity + `read_varint` reuse at this scale" — is **correct and now primary-source-backed**.

---

## 9 · Corrections to the prior pass and to my own pre-research framing (honesty log)

- **Prior "~2× LEB128 lever" was mis-accounted.** The 1.87× is Option C (LEB128 *and* no base64), which is
  unreachable in-source. The realizable levers are A (−29%, costs a 2nd codec) and B (−25%, free) — and
  they're near-substitutes, not complements, because LEB128 re-forces base64. The *free* lever is B
  (base64), and LEB128 (which the prior pass and my pre-research framing both named as "the win") is the
  one to **skip**.
- **Agent-1's "Google 1's-complement ≠ protobuf zig-zag" caveat is false** and was excluded: `~(v<<1)`
  for negatives **is** `(v<<1)^(v>>63)` — the identical operation (verified by hand: −1→1, −2→3, and the
  `decode()` comment at `polyline.rs:41`). The RFC's codec is self-consistent.
- **"Metre halves the deltas" (a framing I'd have accepted) is imprecise:** decimetre→metre shrinks
  *quantized* magnitudes ~10×; the *byte* saving comes from crossing the varint 1-char boundary, and is
  terrain-dependent (9–39%), not a flat 2×.
- **The prior pass's other lever, "(b) per-run grade," is deliberately out of scope here.** It's not a
  codec-efficiency change — it's a *data-model* change (encode one grade per merged segment instead of one
  elevation per vertex), which couples the wire format to the merge stage and is owned by `hills.md`. It
  could shrink the channel by sending *fewer values*, but that's an orthogonal axis from "which encoding
  is most efficient," so it isn't weighed against the candidates above.

---

## Sources

**Primary (specs / papers / RFCs):**
[TWKB spec](https://github.com/TWKB/Specification/blob/master/twkb.md) ·
[Google Encoded Polyline Algorithm](https://developers.google.com/maps/documentation/utilities/polylinealgorithm) ·
[protobuf encoding (LEB128/zig-zag)](https://protobuf.dev/programming-guides/encoding/) ·
[MVT 2.1 spec](https://github.com/mapbox/vector-tile-spec/blob/master/2.1/README.md) ·
[TopoJSON spec](https://github.com/topojson/topojson-specification/blob/master/README.md) ·
[Cesium quantized-mesh](https://github.com/CesiumGS/quantized-mesh) ·
[Mapbox Terrain-RGB](https://docs.mapbox.com/data/tilesets/guides/access-elevation-data/) ·
[Mapzen/Terrarium (joerd)](https://github.com/tilezen/joerd/blob/master/docs/formats.md) ·
[Lemire & Boytsov, *Decoding billions of integers/sec* (arXiv:1209.2137)](https://arxiv.org/abs/1209.2137) ·
[Stream VByte (Lemire)](https://lemire.me/blog/2017/09/27/stream-vbyte-breaking-new-speed-records-for-integer-compression/) ·
[Chimp, VLDB 2022](https://www.vldb.org/pvldb/vol15/p3058-liakos.pdf) ·
[Gorilla, VLDB 2015](https://www.vldb.org/pvldb/vol8/p1816-teller.pdf) ·
[RFC 1952 (gzip)](https://www.rfc-editor.org/rfc/rfc1952) ·
[RFC 8878 (zstd)](https://datatracker.ietf.org/doc/html/rfc8878) ·
[OSM SRTM accuracy](https://wiki.openstreetmap.org/wiki/SRTM) ·
[Google Elevation API](https://developers.google.com/maps/documentation/elevation/start)

**In-repo (verified this pass):** `packages/wasm-engine/src/polyline.rs:17` (`read_varint`, 5-bit-locked),
`:32` (`zigzag`, format-agnostic), `:44` (`decode`).

**Confidence:** the KEEP verdict, the standards-convergence (§2), the Lever-A/B accounting (§4), the
Gorilla double-kill (§5), and the quantization analysis (§7) are primary-source-backed and/or
hand-verified. Softer: the empirical compressor byte-counts (§6, payload-dependent — but the structural
disqualifier is primary) and the negative finding "no better 1-D elevation standard exists" (§2,
non-exhaustive by nature).
