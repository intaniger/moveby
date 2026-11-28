# EngineConfig decoder — WASM footprint & wire-size measurements (2026-06-21)

Measured against HEAD `6f22576`, isolated worktree, `wasm-pack build --release --target bundler`
(bundled wasm-opt v117). Compression: `brotli -q 11`, `gzip -9`. Decoder costs measured ADDITIVELY
on V0 (probe forced to link via `#[wasm_bindgen]`, runtime `&[u8]`/`JsValue` arg ⇒ no DCE). Migrated
estimate = V1 (serde removed) + decoder marginal. Probes are REPRESENTATIVE (exercise the runtime +
key field types: string / f32 / varint-index / repeated / optional), not the full EngineConfig — the
full decoders are larger but same order; the gap WIDENS for prost/quick-protobuf (a Message impl per
type) and stays gentle for the hand-rolled options (shared primitives).

> **⚠ CORRECTION (as-built 2026-06-21) — the −48% / ≈half / ~31 KB figures below are SUPERSEDED.**
> The §A floor (33,040 br) was measured with a STUB `new` that also dead-code-eliminated ~6.6 KB of
> validators (only reachable via `from_parts`←`new`), so it over-credited serde. And the +380 br
> js-sys probe (line 22) under-measured the REAL 12-struct decoder — the shipped decoder costs **4.9 KB
> br**, not 0.4. Built numbers: serde **63,941** → engine+validators floor (serde out, decoder stubbed)
> **39,691** → **shipped 44,604 br = −30% (−19.3 KB)**. serde's true cost = **24.3 KB br** (not ~31).
> The hedge at line 26 ("a few KB… immaterial") was right in kind, wrong in size. **Decision unchanged**
> (zero deps + no producer/wire change win it, not footprint); only the magnitude was optimistic.
> Lesson: for a footprint gate, measure the FULL impl, never an additive probe + a stubbed floor.

## A) Shipped release .wasm — decoder footprint (THE lever for network time)

| option (config decoder)             | raw B   | brotli B | gzip B  | vs now (brotli) |
|-------------------------------------|---------|----------|---------|-----------------|
| A. serde-wasm-bindgen  (NOW)        | 199,776 | 63,996   | 78,230  | —               |
| floor: serde + swb removed, no dec. |  93,003 | 33,040   | 39,079  | −48%            |
| C-obj. hand-rolled js-sys (JS obj)  |  94,466 | 33,420   | ~39,5   | −48%            |
| C-bytes. bespoke varint (reuse codec) | 93,891 | 33,341  | 39,403  | −48%            |
| B1. quick-protobuf library          |  95,883 | 33,859   | 39,958  | −47%            |
| B2. prost library                   |  98,798 | 34,922   | 41,237  | −45%            |

Marginal decoder add (additive on V0, clean): bespoke-bytes +888 raw / +301 br · js-sys-obj +1463 /
+380 · quick-protobuf +2880 / +819 · prost +5795 / +1882.

**[SUPERSEDED — see the CORRECTION block above.]** This read serde's cost as ~31 KB br ≈ HALF and the
replacement as ≤1.6 KB noise. As built, serde's true cost is **24.3 KB br** and the hand-rolled decoder
is **4.9 KB** (not noise) — the `None`-stub floor DCE'd ~6.6 KB of validators (the "a few KB" hedge,
under-sized) and the +380 br probe under-measured the full decoder. Delivery format (bytes vs JS object)
≈ 80 B brotli — irrelevant (this part holds).

## B) Config WIRE payload (real deployed route, secondary axis)

Real geometry (the bulk of any config): polyline 8878 deltas, elevation 4439.

| field     | ASCII string (now) raw→br | raw LEB bytes raw→br | brotli delta |
|-----------|---------------------------|----------------------|--------------|
| polyline  | 16,007 → 9,635            | 12,268 → 9,458       | −177 B (1.8%)|
| elevation | 5,952 → 3,688             | 4,594 → 3,693        | +5 B (0%)    |

Binary geometry is ~37% smaller UNCOMPRESSED but **after brotli the win evaporates** — brotli
compresses both to the same information content. Protobuf's "no base64/ASCII inflation" wire
advantage ≈ 0 once brotli'd. Structured remainder (scenery/text) is tiny + brotli-friendly (repeated
keys compress away). Config is NOT fetched today (studio builds it live as a JS object; production
`apps/resume` not wired).

## C) Dominant network assets (for scale)
WASM 64 KB brotli (→ **44.6 KB** after this change, as built) · textures objects-sprite.webp 61 KB +
grass-texture.webp 34 KB + font atlas 2.4 KB ≈ 98 KB (already-compressed images) · minecraft_fnt.json
25 KB (separate cached asset). Config payload ~13 KB brotli (mostly geometry).

## Conclusion (corrected to as-built — see the CORRECTION block in §A)
Objective = minimize assets network time. The lever is the decoder's permanent WASM footprint, not
the config wire bytes. Dropping serde-wasm-bindgen + hand-rolling the decoder = **−19.3 KB brotli
(−30%)** (serde's true cost 24.3 KB; the hand-rolled decoder adds 4.9 KB). Most on-ethos (Core
Principle 1, zero libraries) + least disruptive: a hand-rolled js-sys decoder keeping the live
JS-object delivery (**no dep, no producer/wire change**). A protobuf LIBRARY was NOT built; it is
declined because it (a) adds a 3rd-party runtime (against zero-libraries) AND (b) forces a bytes
delivery change (the studio builds a JS object today) — its wire benefit is ~0 after brotli, and the
footprint comparison is moot (never measured; the earlier "costs MORE WASM" was a probe artifact).

## D) Font/glyph payload — the ONE place binary beats brotli'd JSON (follow-up, Tiger)

Real `minecraft_fnt.json`: 95 glyphs, 256² atlas. Unlike the geometry (delta-varints near entropy),
the glyph table's **derived float UVs** (`x/scaleW` → `"0.1234567"`) are high-entropy decimal text that
brotli cannot crush — so here binary float32 DOES win, and the integer source wins biggest.

| font encoding (brotli = wire) | raw B | brotli B |
|---|---|---|
| A. full BMFont JSON (fetched today)        | 25,716 | 1,144 |
| thin GlyphTable JSON (derived float UVs)   | 12,608 | 1,464 |  ← float text compresses WORSE than the integer source |
| B. thin protobuf (float32 UVs)             |  3,040 |   925 |
| D. integers protobuf (derive UV in engine) |  1,654 |   715 |
| C. bespoke integers (derive UV in engine)  |    895 |   599 |

Findings: (1) protobuf/binary beats JSON for the font (925 vs 1,464 thin / 1,144 full) — the geometry's
"brotli erases the edge" does NOT generalise to float-heavy DERIVED data. (2) But the real lever is
**not protobuf** — it is keeping INTEGER pixel coords and deriving the UV (`÷scaleW`) in the engine:
bespoke-int 599 < pb-int 715 < pb-float 925. (3) Scale: best-case saving ≈ **0.5 KB brotli**, on a
SHARED, cacheable, downloaded-once asset (one font for all resumes) — real but ~60× smaller than the
~31 KB WASM serde win. (4) Actionable form = a **text-rendering / engine-text.v1 contract** choice
(`GlyphRecord` carries integer pixel coords + the engine computes UVs), NOT a protobuf library — the
font rides the same EngineConfig decoder either way.

## E) Many REPEAT roadside objects (Tiger's motivation: a future config with thousands)

`repeat` expands CLIENT-SIDE today (`objects.ts placements()`, cap 5000) into a flat
`scenery.objects` list, so a future scene = thousands of records. Realistic 3,405-object scene
(trees/bushes/posts as repeat groups), brotli = wire:

| encoding (3,405 objects) | regular repeats | with per-object jitter |
|---|---|---|
| 1. flat JSON (now)              | 199.5 KB → **3,379 B br** | 271.9 KB → 28,691 B br |
| 2. flat protobuf (float32)      | 73.2 KB → **3,506 B br** (WORSE than JSON) | 73.2 KB → 15,532 B br |
| 3. flat bespoke delta-varint    | 24.6 KB → **76 B br** | 24.6 KB → **3,540 B br** |
| 4. COMPACT repeat (NOT expanded)| 0.4 KB → **109 B br** | n/a (true jitter needs the flat list) |

Findings: (1) **protobuf is the WRONG tool even here** — for regular repeats it is *worse* than JSON
after brotli (3,506 vs 3,379; float32 fields are higher-entropy than the regular text brotli crushes),
and where jitter makes it win over JSON it is still **4× worse than a bespoke delta-varint** (15.5 vs
3.5 KB). (2) **delta-varint** (s is monotonic after the engine's sort ⇒ Δs; the geometry codec idiom)
beats protobuf **4–45×**. (3) **The real lever is architectural — don't expand the repeat into the
config.** Carry it compact (a scatter descriptor: `{s, interval, count, lateral, sprite, …}`) and let
the ENGINE expand it at emit (109 B, and it also kills the per-frame buffer bloat + the 5000-cap
footgun) — the "merge in data, not renderer" lesson (Foundations §5: a straight = one quad) applied to
scenery. (4) The WASM DECODER footprint is unchanged by object count (a loop); decode is a one-time
cold cost. So the repeat requirement strengthens: hand-roll the decoder (a protobuf LIBRARY is
dominated on BOTH wire and footprint), and for the repeat-heavy production wire use a bespoke
delta-varint blob (option C-bytes) or — better — an engine-side scatter primitive (a future
scenery/segments RFC).
