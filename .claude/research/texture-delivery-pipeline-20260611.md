# Research — Texture Delivery Pipeline (raw resource → WebGL texture)

> **Date:** 2026-06-11 · **Method:** deep-research workflow (`wf_a037bc96-ed6`), 5 angles · 25 sources ·
> 121 claims extracted · top-25 adversarially verified (3-vote, Opus) → **21 confirmed, 4 killed** ·
> synthesis Opus 4.8. The 4 kills are retained below — each *sharpens* the conclusion.
> **Backs:** `roadside-objects.md` §3 + `roadside-field.md` Decision 3 (the JS-owns-pixels decision;
> the citing RFC — then `roadside-scenery.md` — was split 2026-06-11, field renamed in place) and
> Foundations §12's RFC hook (the field-F3 / objects-ST0 spikes). **Threat model:** assets
> build-time-baked + developer-verified — not untrusted input.

## Bottom line (answers the research question)

**The minimal-time-to-WebGL pipeline is H1 (JS-only), refined.** `fetch` → `createImageBitmap(blob,
{premultiplyAlpha:'none', colorSpaceConversion:'none'})` → `texImage2D(ImageBitmap)`. **WASM never
touches pixels.** Two additive refinements over today's §3 text: (a) the explicit `createImageBitmap`
options contract, and (b) a **build-time re-encode** of the 1.74 MB PNG (zero runtime cost, zero new
code). **The engine WASM API surface stays texture-free — §3 does not flip.**

The decisive result is **premise check P1** (confirmed 3-0): every browser-native format — PNG, WebP,
**AVIF** — decodes end-to-end into a `texImage2D`-compatible source with **no application decoder**.
So "smaller wire format" and "decode in WASM" are **independent axes**, and **H2 as stated dissolves**:
you can pick a smaller format *and* keep browser decode. H2 (decode-in-WASM) would only *add* a ~1.7 MB
encoded-bytes JS→WASM copy-in for **zero** decode benefit, and a full WASM codec (~4.6 MB wasm-vips) is
larger than the asset it decodes — a Core-Principle-1 non-starter.

> ⚠️ **What the evidence does NOT support:** the intuition "WASM decodes *slower* than the browser."
> Its only direct first-party data (native-vs-wasm libvips multipliers) was **refuted (1-2)**. H1 wins
> on **P1 (there is no decode to do)** + **dependency size**, *not* on a speed claim. Don't assert the
> speed argument in the RFC.

---

## 1. Decision matrix (this asset: 1254×1254, 8-bit RGB, 1,741,558 B)

Decoded residency is format-independent (C6): **RGB8 = 1254²·3 = 4,717,548 B ≈ 4.72 MB**; padded
**RGBA8 = 6,290,064 B ≈ 6.29 MB**. Only `compressedTexImage2D` changes that. "ms" cells are **ST0
measurements**, not source-settled — left as ranges/`spike`.

| Option | Wire bytes (est.) | Decode locus | Copies fetch→…→GL | Upload source + conversion | VRAM resident | Runtime dep | Browser floor | Retro/cutout quality risk |
|---|---|---|---|---|---|---|---|---|
| **PNG as-is** (baseline) | 1.74 MB | browser-native | 1 upload copy¹ | `ImageBitmap`, opts at decode | 4.72 / 6.29 MB | **0** | universal | none (lossless) |
| **Build-optimized PNG** (oxipng / pngquant) | ≈1.4–1.7 MB (oxipng lossless, modest on photo); pngquant lossy = big but banding | browser-native | 1 upload copy¹ | same | 4.72 / 6.29 MB | **0** (build-time tool) | universal | none (oxipng) · banding (pngquant palette) |
| **WebP lossless** | **≈ −26 % corpus avg → ~1.3 MB** (underperforms on photo — measure) | browser-native | 1 upload copy¹ | same | 4.72 / 6.29 MB | **0** | Chrome/FF/Edge; **Safari 16+** | none (lossless) |
| **WebP lossy** ★ | **likely −50 %+ → ~0.6–0.9 MB** (photo-friendly) | browser-native | 1 upload copy¹ | same | 4.72 / 6.29 MB | **0** | **Safari 14+** (~97 %) | lossy artifacts on a *tiled* ground; alpha-edge risk for cutout atlas |
| **AVIF** | **best, ~−50–70 %** | browser-native (decode slower than WebP) | 1 upload copy¹ | same | 4.72 / 6.29 MB | **0** | Chrome 85 / FF 93 / **Safari 16.4+** (~93 %) | lossy: same tiling concern; slower decode (off critical path) |
| **QOI → decode in WASM** | **NO win: +8–20 % vs libpng on photo → ~1.9–2.1 MB** | WASM (hand-rolled ~300 LOC) | **+1 JS→WASM copy-in**, then WASM→GL | `Uint8Array` view → `texImage2D(…,srcData)` | 4.72 / 6.29 MB | sub-MB (hand-rolled) — *against CP1 spirit* | universal (own decoder) | none, but **no benefit** |
| **KTX2 / Basis → `compressedTexImage2D`** | small (compressed) | **transcode in WASM** (Basis) | transcoder copies → `compressedTexImage2D` | compressed blocks | **~4–8× smaller² (the ONLY row that changes residency)** | **Basis transcoder .wasm² (needs-source)** | **extension-gated** (S3TC desktop / ETC mobile / ASTC newer) — not universal single-format | **block artifacts on crisp pixel-art + 1-bit cutout alpha²** |

¹ **No path is truly zero-copy** (confirmed): the final `texImage2D` incurs ≥1 CPU-side copy/convert
on *every* path (Firefox `texImage2D(ImageBitmap)` is not a by-reference GPU-process handoff — the
fast path was never implemented; Mozilla bug 1486454, still open). H1 wins on copy *count* because H2
adds the encoded-bytes copy-in on top of that same unavoidable upload.
² **Medium / needs-source.** The WebGL-1 *extension-gating* of compressed formats is confirmed 3-0
(spec verbatim); the 4–8× VRAM figure, the transcoder byte/ms cost, and the pixel-art degradation are
Foundations §12 / general knowledge — **not** in the verified set. Treat as a spike item if ever pursued.

★ = recommended wire format **for the opaque road texture**, pending the ST0 measurement.

---

## 2. Recommended pipeline contract

### 2a. Build step (offline — zero runtime cost, zero new code; precedent: msdf-atlas-gen)

1. **Re-encode** the road texture. Measure `cwebp` **lossless *and* lossy** on the *actual* asset
   (the 26 % figure is a corpus average that underperforms on photographic 8-bit RGB). For the opaque,
   tiled ground, **lossy WebP** is the likely winner (photo-friendly, ~97 % support); keep **lossless
   WebP** or **oxipng-PNG** as the artifact-free fallback. Ship the chosen file under a content-hashed
   name with `Cache-Control: immutable`.
2. **Resolve POT here, not at runtime.** 1254² is NPOT. WebGL-1 permits NPOT **only** with
   `CLAMP_TO_EDGE` + no-mips (which matches scenery Decision 3's `NEAREST`/no-mips bundle). **But a
   *tiling* ground texture needs `REPEAT`, which NPOT forbids** → it must be resized to POT. The
   filename implies tiling, so the default is a **build-time resize to a POT square**. Note the VRAM
   swing: **1024² = 3.1 / 4.2 MB** (loses detail), **2048² = 12.6 / 16.8 MB** (triples residency). ST0
   picks the size; the resize itself is free at build time. *(If ST0 finds the texture is used
   `CLAMP_TO_EDGE` — a single full-screen apron, not tiled — keep it NPOT at native 1254² and skip the
   resize.)*

### 2b. Runtime (JS owns every step; WASM API delta = **none**)

```js
const res    = await fetch(textureUrl);            // hashed asset, Cache-Control: immutable
const blob   = await res.blob();                   // encoded bytes — never enter WASM
const bitmap = await createImageBitmap(blob, {
  premultiplyAlpha:    'none',                      // §12: PNG/atlas is never premultiplied
  colorSpaceConversion:'none',                      // 'default' is impl-specific → must pass 'none'
});                                                 // call inside a Worker to decode off-main-thread
gl.bindTexture(gl.TEXTURE_2D, tex);
gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGB, gl.RGB, gl.UNSIGNED_BYTE, bitmap);  // RGBA for the cutout atlas
// NEAREST mag+min, no mips; CLAMP_TO_EDGE (NPOT) or REPEAT (POT-resized).
```

- **`ImageBitmap`, not `HTMLImageElement`.** For `ImageBitmap` the WebGL `UNPACK_*` pixel-store flags
  (`FLIP_Y`, `PREMULTIPLY_ALPHA`, `COLORSPACE_CONVERSION`) are **ignored** — conversion control must be
  set in `createImageBitmap` options. `HTMLImageElement` can force a **synchronous main-thread decode**
  at upload time (confirmed, Chrome graphics engineer 3-0), and requesting conversion-skip on it
  historically forced a sync re-decode.
- **`UNPACK_FLIP_Y_WEBGL` is moot** → §3's existing "unflipped upload, author UVs with v=0 at the top
  row" decision **stays valid** (the flip flag is ignored for `ImageBitmap` regardless).
- **Delivery:** optional `<link rel="preload" as="image" fetchpriority="low">` — the texture is **off
  the first-paint path** (the untextured road draws first; scenery is additive), so it must not compete
  with the WASM module / first road frame. Brotli/gzip on the asset ≈ **0 gain** (already image-compressed).

### 2c. What changes in `roadside-scenery.md` §3 *(historical — now `roadside-objects.md` §3; the field's texture contract is `roadside-field.md` Decision 3/§4 — the 2026-06-11 split)*

**Nothing structural — §3 is confirmed.** Two additive notes: cite this research for the
JS-owns-pixels decision, and replace "`gl.texImage2D(…, img)`" with the `createImageBitmap`-options
contract above. The WASM seam (scene script + asset manifest, no pixels) is unchanged.

---

## 3. ST0 measurement plan (Foundations §12 hook — verify locally before relying)

**Time (on the actual 1254² asset, both PNG and re-encoded WebP lossless+lossy):**

| Leg | How | Threshold that flips the recommendation |
|---|---|---|
| Cold fetch | DevTools, throttled 4G (~10 Mbps) + cached (warm ≈ 0) | If fetch dominates on 4G *and* WebP doesn't help enough → try AVIF lossy |
| Decode | `performance.now()` around `createImageBitmap` | If main-thread decode > ~100 ms (jank) → move `createImageBitmap` into a Worker |
| `texImage2D` | `performance.now()` around the call | — |
| First-draw stall | time to the first frame that *samples* the texture | If upload+stall > ~16 ms on its frame → upload during a loading screen / before first scenery frame |
| VRAM residency | decoded size × atlas count | If VRAM (not wire) is the measured ceiling → *then* reconsider GPU-compressed (C4), accepting the transcoder dep + cutout-quality risk |

**Also settle in ST0** (no source resolves these): the **NPOT-vs-resize** fork (does the texture tile →
`REPEAT` → must be POT?), and the **WebP lossless-vs-lossy** pick on the real photographic asset.

---

## 4. Per-claim verdicts (C1–C6)

- **C1 — *split verdict.*** "WASM adds ≥1 full-image copy" = **CONFIRMED** (encoded-bytes JS→WASM
  copy-in; `passArray8ToWasm` mallocs+copies into linear memory). "Browser beats WASM on decode
  *speed*" = **NOT ESTABLISHED** — the only direct evidence (libvips native-vs-wasm) was **refuted
  (1-2)**. H1's win rests on the copy-count + P1 + dep-size, **not** speed.
- **C2 — CONFIRMED (3-0, the load-bearing finding).** WebP/AVIF need no JS/WASM decoder; the browser
  decodes them natively into `texImage2D`-compatible sources (`createImageBitmap(Blob)` runs UA image
  sniffing + decode; WebGL-1 `TexImageSource` admits `ImageBitmap`/`HTMLImageElement`/… directly).
  This is what dissolves H2-as-stated and confirms §3.
- **C3 — CONFIRMED, with a browser-dependency caveat.** `ImageBitmap` + options is the cheapest
  *correct* upload source (conversions at decode time; `HTMLImageElement` can force a sync main-thread
  decode — 3-0). But "`ImageBitmap` is *faster*" is **browser-dependent** (Firefox showed no speedup;
  decodes `ImageBitmap` synchronously on the main thread — 2-1). The recommendation stands on
  correctness/contract grounds; the perf delta is an ST0 measurement (and likely a non-issue since the
  texture loads once, off the critical path).
- **C4 — *half-confirmed.*** Extension-gating = **CONFIRMED (3-0, spec verbatim:** core WebGL-1 defines
  no compressed formats; `compressedTexImage2D` → `INVALID_ENUM` without an extension). The 4–8× VRAM /
  Basis-transcoder-required / pixel-art-degradation halves = **medium / needs-source.** **Recommend
  AGAINST GPU-compressed for v1** (extension-gated + runtime transcoder dep + uncharacterized cutout
  quality risk); revisit only if VRAM becomes the measured bottleneck.
- **C5 — CONFIRMED, directional (3-0).** Build-time re-encode cuts wire size at zero runtime cost;
  lossless WebP ≈ −26 % corpus avg (vs *optimized* PNG, not a strawman: −23 % vs ZopfliPNG). Corpus
  average underperforms on photographic content → **measure lossy too** on the real asset. The
  no-new-code first move.
- **C6 — CONFIRMED (spec-grounded + local arithmetic).** Wire size ≠ upload cost: decoded dimensions
  set `texImage2D` time and VRAM (4.72 MB RGB8 / 6.29 MB RGBA8) for every non-extension format; only
  `compressedTexImage2D` changes residency. A build-time re-encode helps the **network leg only**.
  (`texImage2D` ms + first-draw stall are ST0 measurements, not source-settled.)

---

## Verifier kills — 3 genuine, 1 false-negative (reconciled against in-repo evidence)

Three kills are real and *sharpen* the conclusion; the fourth is a sourcing false-negative I
**overrode** against this engine's own shipped code (verify-before-assert — primary in-context
evidence outranks a verifier vote).

| Killed claim | Vote | Disposition |
|---|---|---|
| "`ImageBitmap` reaches `texImage2D`-ready with **zero extra copy**" | 0-3 | **Genuine.** No path is zero-copy at the final upload → H1 wins on copy *count*, not zero-copy. |
| "`createImageBitmap(Blob)` decodes **off the main thread** automatically" | 0-3 | **Genuine.** Browser/version-dependent (Firefox decodes on the main thread) → off-main-thread is a Worker *choice*, not automatic. |
| "Native libvips beats wasm-vips 8.3×/3.6×/2.2×" | 1-2 | **Genuine.** Removes the "WASM is slower" speed argument → H1 rests on P1 + dep-size instead. |
| "wasm-bindgen exposes WASM memory to JS as a **view**, not a copy" | 0-3 | **FALSE-NEGATIVE — the claim is TRUE.** It is exactly this engine's landed zero-copy seam (`fill_and_view` / `Float32Array::view`, Foundations §6, `zero-copy-vertex-upload`). The 0-3 is a sourcing artifact: the cited wasm-bindgen page covers passing slices *into* WASM, not `.view()` *out*, so skeptics scored "source doesn't support the claim." **Correction:** WASM→JS view-creation **is** zero-copy. This does **not** rescue H2 — H2's real penalty is the *encoded-bytes copy-**IN*** (JS→WASM, `passArray8ToWasm0` malloc+copy ~1.7 MB) **+** no decode benefit (P1) **+** dep size, all established independently of this claim. The WASM→JS leg (where the view-fact applies) is the one part H2 *doesn't* pay for; H1 still wins by paying no copy-in at all. |

## Sources (tiered)

**Primary (specs / browser-team / first-party):** WebGL 1.0 spec (registry.khronos.org/webgl/specs/latest/1.0/) ·
WHATWG HTML / ImageBitmap (html.spec.whatwg.org, wiki.whatwg.org/wiki/ImageBitmap_Options) ·
MDN `createImageBitmap` + `texImage2D` · Mozilla bug 1486454 · WebKit bug 102161 ·
wasm-bindgen number-slices reference · libvips-for-WebAssembly (libvips.org) · Google WebP
(developers.google.com/speed/webp) · QOI (github.com/phoboslab/qoi) + qoiformat.org/benchmark ·
`WEBGL_compressed_texture_s3tc` registry · BinomialLLC/basis_universal · Khronos KTX guides.
**Secondary/blog (corroboration only):** toji.dev WebGPU best-practices (Chrome engineer) ·
PlayCanvas texture-compression · web.dev fetch-priority · jakearchibald.com caching ·
siipo.la lossless-format comparison · debugbear gzip/brotli · jakesgordon/javascript-racer.

> **Confidence discipline:** high-confidence findings rest on ≥2 primary sources with unanimous
> verifier votes; **medium** marks single-source, browser-version-specific, or §12/general-knowledge
> claims. Decoded-size figures are locally computed arithmetic on the actual asset (not a "claim").
> Every `ms` cost is explicitly deferred to ST0.
