# Font Delivery Pipeline for Rust, WebAssembly, and WebGL Text

## Scope and the hinge premise

Your prompt fixes four constraints that matter more than any micro-benchmark: the engine is Rust → WASM → raw WebGL 1, projection must stay single-sourced in Rust, the atlas-image fetch/decode/upload leg is already settled and should not be re-litigated, and the recommendation must explicitly surface disagreement where the evidence diverges from the tentative RFC. It also makes **P1** the hinge premise: if the resume text is a **fixed build-time charset**, the optimization target is very different from a dynamic/user-supplied text system. That premise is the fork that decides the architecture. fileciteturn0file0

My independent cross-check lands in a slightly different place than the tentative decision. I agree with the **fixed-charset outcome**—ship a **pre-baked MSDF atlas** for the primary path—but I do **not** agree with two pieces of the written rationale as currently stated. First, the claim that an MSDF atlas is “the same order as a single web-font file” is weak to false for a fixed Latin subset; local measurement in this session found an **Inter Regular 70-glyph WOFF2 subset** at **5,808 bytes** unhinted and **6,784 bytes** hinted, while conservative locally generated **distance-field atlas PNG proxies** for the same subset measured **33,119 bytes** at 256² and **86,949 bytes** at 512². Second, the claim that through-WASM copies are only “hundreds of bytes per frame” is understated for the seam you described: with **6 non-indexed verts/glyph** and `[x, y, u, v]` as 32-bit floats, the vertex stream is **96 bytes/glyph**, so a 70-glyph label is about **6.7 KB/frame**, not a few hundred bytes. The design still comes out favoring through-WASM, but for **correctness and architectural coherence**, not because the copy practically vanishes. fileciteturn0file0

The most important positive result is still intact: authoritative sources support **MSDF over bitmap and over 1-channel SDF** when the requirement is “stay crisp under scale, depth, and rotation.” Chlumský’s thesis shows why ordinary SDFs round corners and why the **median of three channels** reconstructs corners far more accurately, with sharp-corner error reduced by **orders of magnitude** in his measurements. Green’s Valve paper independently makes the same point from the older SDF side: a single signed distance field rounds corners at lower resolutions, and multiple channels preserve intersecting edges. citeturn14view0turn15view0turn38view1turn10view0turn11view0

The second large result is that **wire bytes are not the deciding axis** for the fixed-charset branch. WOFF2 is explicitly designed for better web-font compression than earlier formats and is implemented across major browsers, so a subsetted font can indeed be tiny on the network. But the fixed-charset baked-atlas path avoids a browser-independent **WOFF2 decoder**, a **font parser**, a **glyph shaper beyond simple advance/kerning**, and an **MSDF generator** at runtime. Under your “zero runtime dependencies” rule, that matters more than winning a few tens of kilobytes on a non-blocking additive asset. citeturn20view0turn22view0turn37view0turn37view1

## Decision matrix and where the evidence disagrees with the RFC

The matrix below uses one explicit assumption, because your prompt requires a concrete asset before generalizing: **Inter Regular**, with a **70-glyph “resume display” subset** consisting of `A–Z`, `a–z`, `0–9`, space, and `.,-&':/`. That is not your actual charset; it is a named, reproducible proxy. For comparison, I also locally measured printable ASCII 95, which came out only slightly larger in WOFF2. The WOFF2 numbers below are **local measurements in this session** using `pyftsubset`; the atlas PNG figures are **local lower-bound-ish proxies** from generated distance-field atlases, not exact `msdf-atlas-gen` output, so the atlas wire column still needs ST1 confirmation. The decoded VRAM column follows your inherited atlas rule: for the settled browser image path, a PNG atlas behaves like an **RGBA8-class residency budget of `W × H × 4` bytes**, regardless of the compressed file size. fileciteturn0file0

| Path | Wire bytes on the named asset | Decoded VRAM | Runtime decode / generate locus | New runtime dep bytes | Crisp under scale + rotation | Crisp under minification + oblique | JS ↔ WASM ↔ GL copy story | Per-frame cost | Charset flexibility | Submitted verts / glyph |
|---|---:|---:|---|---|---|---|---|---|---|---:|
| **Pre-baked MSDF atlas** | **Local proxy:** ~33 KB at 256², ~87 KB at 512², plus small metrics metadata | 256² → **256 KB**; 512² → **1.0 MB** | No runtime glyph generation; only atlas fetch, JSON parse, layout, upload | **None** | **Yes**; best of atlas options for corner fidelity | **Good but not magic**; still aliases in severe minification | One-time metrics handoff; per-frame projected quad stream | Low steady state; same quad path as sprites | **Fixed / bounded** | 6 submitted / 4 logical |
| **Pre-baked SDF atlas** | Likely smaller than MSDF atlas wire, but still atlas-sized | Same atlas residency rule under settled image path | No runtime generation | **None** | **Mostly**, but corners round | Weaker than MSDF | Same as MSDF | Low | Fixed / bounded | 6 / 4 |
| **Pre-baked bitmap atlas** | Often smallest atlas wire for a given dimension | Same atlas residency rule | No runtime generation | **None** | **No** for arbitrary enlargement/rotation; crisp only at authored scale or with `NEAREST` pixel-art intent | Poor for the stated requirement | Same as MSDF | Low | Fixed / bounded | 6 / 4 |
| **Runtime MSDF generation in WASM** | WOFF2 subset can be tiny: **local** 70-glyph Inter WOFF2 **5.8–6.8 KB**; raw OTF subset **11.9 KB** | Atlas residency after generation/upload, same as baked atlas | **WASM** must decode font, parse outlines, generate MSDF, pack atlas | **Large exception required**: WOFF2 decoder or larger raw font wire, parser, generator, likely shaping | Yes, if implemented well | Same MSDF minification caveats | More copies and more glue during generation path | Higher cold-start cost | Dynamic / on-demand | 6 / 4 |
| **Runtime browser-canvas raster atlas** | WOFF2 subset can be tiny; browser loads font natively | Atlas residency after raster/upload | **Browser font engine + Canvas** | **None** beyond platform APIs | **No** for broad arbitrary scaling; bitmap limits remain | Weakest under enlarged or oblique usage | JS owns raster/metrics; WASM can still own projection | Cold-start can be low; steady-state similar to atlas | **Good** for dynamic text | 6 / 4 |
| **Vector tessellation / exact vector rendering** | Very small wire if font is shipped as outlines | Little to no atlas VRAM, but more geometry | Runtime tessellation or exact curve rendering | **Substantial exception** | Highest theoretical quality | Best theoretical minification behavior | Moves complexity into CPU/GPU geometry path | Higher CPU/GPU cost; variable vertex count | Dynamic | Variable, often high |

Two disagreements emerge clearly from that table.

The first is **C5**. For a fixed Latin subset, a WOFF2 subset is not merely “the same order” as a likely atlas PNG; it is often **materially smaller**. WOFF2 exists precisely to improve font compression for web delivery, and `fonttools subset` is explicitly designed to subset fonts by text or Unicode set for webfont use. In this session, the named 70-glyph Inter subset came out at **5.8 KB unhinted WOFF2**, **6.8 KB hinted WOFF2**, and **7.7 KB** for printable ASCII 95. That means the RFC rationale should be corrected: **H1 does not win because atlas wire is about the same as a webfont subset. H1 wins because, for fixed text, it removes all runtime font-processing work and all runtime dependency pressure.** citeturn20view0turn22view0

The second is **C4**. The through-WASM path is still the right path, but not for the byte-count reason currently written. With your seam, one glyph costs **6 verts × 4 floats × 4 bytes = 96 bytes** before the JS upload step even begins. That means a 60–70 glyph label costs roughly **5.8–6.7 KB/frame**, and ASCII 95 would be **9.1 KB/frame** if all of it were active at once. Against a **~44 KB/frame** precedent, that is still a minority share, but it is not invisible. The justification for keeping projection in Rust is stronger than the justification for dodging a few JS calls: Mozilla’s Interface Types explanation is explicit that today’s boundary friction is not just “call overhead,” but **type conversion and extra placement into JS-heap / renderer-heap representations** when moving values toward browser APIs. fileciteturn0file0 citeturn25view0turn36view4turn30view0

There is also one subtle but important implementation correction. For **MSDF**, the right texture filtering is **not `NEAREST`**. Green’s SDF paper relies on hardware **bilinear interpolation** of the distance field, and Chlumský’s thesis makes the same point: distance fields work because the field changes smoothly enough to be sampled and interpolated at higher resolution. `NEAREST` is for exact texel preservation in bitmap art; MSDF sharpness comes from **distance reconstruction**, which needs interpolated samples. The default MSDF sampling mode should therefore be **`LINEAR` magnification and `LINEAR` minification with no mipmaps by default**, not `NEAREST`. citeturn10view0turn44view0

## Recommended pipeline contract

### Fixed-charset primary contract

For the case your prompt presents—a resume rendered from **known strings**—the contract I would ship is:

**Build-time**
: Extract the exact codepoint set from the actual source strings at build time. Do not hand-maintain a “representative” charset in production. Feed that exact set into the atlas generator. Use a **POT atlas** so the engine keeps the option of mip experiments later, but do **not** turn mipmapping on by default for MSDF. `msdf-atlas-gen` is built exactly for this offline job: it loads a specified subset of glyphs from a TTF/OTF, generates a distance field atlas, and emits both the image and structured JSON metadata. Its own atlas-type table says MSDF is the first atlas type in that list that keeps **scalability** and **sharp corners** together. citeturn37view0turn6view2

A practical bake starting point is: **MSDF**, **POT square**, **`pxRange ≈ 4`**, and an initial size target of **256²** for one Latin display face around 70 glyphs, escalating to **512²** only if the oblique/minified probe fails. The author’s guidance is that `screenPxRange()` should never fall below **1**, and that **below 2** antialiasing is likely to fail, which gives you a concrete threshold for the spike. citeturn16view0turn16view1

**On the network**
: Ship **`atlas.png` + `metrics.json`** for the fixed branch. Keep the atlas-image fetch → native decode → JS `texImage2D` leg exactly as inherited from the previously settled texture-delivery work. One extra quality constraint matters for MSDF specifically: Chlumský’s README says the color channels must be interpreted in **linear space, not sRGB**, which aligns with the inherited `createImageBitmap(..., { colorSpaceConversion: 'none', premultiplyAlpha: 'none' })` rule you already settled for image textures. citeturn16view2 fileciteturn0file0

**At init time**
: Let **JS own `JSON.parse`** of the metrics file. Do not add a serde-style JSON dependency in WASM for this path. `msdf-atlas-gen`’s JSON already exposes the pieces you actually need—atlas settings, font metrics, glyph advances, `planeBounds`, `atlasBounds`, and optional kerning. Keep a thin engine-owned schema and transform the upstream generator schema in JS if necessary, so you are not permanently coupled to a third-party JSON layout. citeturn6view2turn6view3turn37view0

For the WASM seam, I would choose **builder calls** for the fixed branch, not a packed bulk blob, because this is a **one-time initialization path** with only tens of glyphs and perhaps a few hundred kerning pairs. The cost center on this seam is not the number of trivial scalar calls; it is object marshalling and unnecessary copying of richer structures. Keeping the seam as simple numeric calls avoids a runtime JSON library in WASM and avoids a typed-array packing step that does not buy you much until the dataset is much larger. If ST1 shows init-time crossings are measurable, you can collapse the same data into two numeric arrays later without changing the public contract shape. citeturn25view0turn30view0

A good engine-facing surface for the fixed branch is therefore something like:

- `text_font_begin(atlas_w, atlas_h, px_range, em_size, ascender, descender, line_height)`
- repeated `text_font_add_glyph(codepoint, advance, pb_l, pb_b, pb_r, pb_t, ab_l, ab_b, ab_r, ab_t)`
- repeated `text_font_add_kern(left_codepoint, right_codepoint, adjust)`
- `text_font_end()`

That keeps JS responsible for parsing and normalization, and keeps WASM responsible for layout and projection.

**At runtime**
: Rust/WASM lays out strings once at construction time from `advance + kerning + planeBounds`, producing glyph-local quads. Per frame, Rust alone calls the existing `Camera::project` for each quad corner, writes the visible glyph window into WASM linear memory, and JS issues the WebGL calls. Do **not** reimplement the projection or perspective divide in JS. The single-source projection rule is a stronger correctness constraint than the incremental copy savings from a JS-side path, especially when the actual copy volume is still only in the single-digit kilobytes for one display label. fileciteturn0file0

On the JS side, the contract should be “**view, don’t duplicate**”: expose the projected vertex window as a TypedArray view over WASM memory, and avoid `.slice()` / fresh-array copies before `bufferSubData` unless a browser quirk forces them. `wasm-bindgen`’s own type documentation describes numeric slices as a JS TypedArray view of WASM memory, which is the right mental model even if your bridge is hand-written rather than generated. The unavoidable copy is the browser/driver upload toward WebGL; the extra JS allocation is the one you can and should avoid. citeturn30view0turn36view4

**In the shader**
: Sample the atlas with **linear filtering**, compute the **median of RGB**, convert that to a signed-distance-like value, and apply edge AA. In WebGL 1, prefer **`OES_standard_derivatives`** so the AA width adapts per fragment. MDN documents that this extension is widely available on WebGL 1 and exposes `dFdx`, `dFdy`, and `fwidth`; Chlumský’s modern guidance is explicit that for **3D perspective** use, `screenPxRange()` should be derived from fragment derivatives when the on-screen texture scale varies across the primitive. Because you are on GLSL ES 1.00, you cannot rely on `textureSize`; pass atlas dimensions or precomputed `unitRange` as uniforms instead. citeturn18view0turn16view0turn16view1

One nuance where I would tighten the RFC: a **CPU-supplied per-label `pxRange` is not equivalent to derivatives** for all of your labels. It is a reasonable fallback for **camera-facing billboards** whose screen scale is approximately uniform across the quad, but it is only an approximation for **flat road signs** seen obliquely, because the texel-to-screen mapping varies across the polygon. So the contract should be: **derivatives when available; uniform fallback only when needed, and only with slightly weaker quality guarantees.** citeturn16view0turn18view0

Finally, keep mipmaps **off by default** for MSDF. The literature here settles the minification problem more strongly than it settles the mip solution: Green says widening the soft region with derivatives reduces aliasing when the texture is minified, and Chlumský warns that when `screenPxRange()` drops too low, AA will fail and the field should be regenerated with a wider range. What I did **not** find in a primary browser-team or spec source was a clean endorsement that ordinary box-filtered mipmaps of an encoded MSDF are “correct.” My read is that they are **not generally correct** because the stored channels encode edge distances whose per-channel median is the meaning-bearing value, so naive averaging is lossy. I would therefore treat “MSDF + mipmaps” as a separate spike item, not a default path. citeturn10view0turn11view0turn16view0turn16view1

### Dynamic-charset fallback contract

If P1 flips and the charset is **not** known at build time, I would **not** jump first to runtime MSDF generation in WASM. I would re-enter the space through **browser-native font loading and canvas rasterization** first.

That dynamic contract is:

**JS**
: load a **WOFF2** subset or font via `FontFace`, wait for `FontFace.load()`, and let the browser’s text stack own font decoding and shaping. Use `OffscreenCanvas` where available so raster work can happen off the main thread or in a worker. Use `measureText()` and rasterize with `fillText()` into a glyph atlas or string atlas; upload atlas regions with `texImage2D` / `texSubImage2D`. WOFF2 is standardized for web-font delivery and implemented in major browsers, `FontFace` is widely available, `OffscreenCanvas` is baseline across browsers as of 2023, and `fillText()` / `measureText()` are mature long-baseline APIs. citeturn20view0turn46view0turn36view1turn31view0turn36view0turn36view2

**WASM**
: continue to own layout policy and all projection. JS hands WASM only numeric glyph metrics and atlas-UV placements for the newly rasterized entries. That preserves your single-source camera math while letting the browser do the part it is already designed to do well.

This branch is a **quality downgrade** from MSDF for large scale changes and repeated oblique views, because it is fundamentally still a bitmap atlas. Chlumský’s thesis treats raster glyphs as simpler but blurrier/pixelated under magnification, and that remains the central reason H3 is the fallback rather than the primary path. But it is still the right **dynamic** fallback ahead of H2 because H3 requires **no runtime parser or generator** in your code, and it implicitly inherits browser shaping and font decoding. citeturn44view0turn31view0turn36view0

If you ever need **dynamic text and MSDF-grade scalability at the same time**, H2 becomes a **named exception**, not the default: it means shipping either a **WOFF2 decoder** plus font parser, or retreating to a larger raw TTF/OTF subset; then an outline loader; then an MSDF generator; and, outside simple Latin, effectively a shaping story as well. Under your current “zero runtime dependencies” rule, that is precisely the branch that should require an explicit architectural exception. WOFF2’s own spec makes plain that it is not just a raw sfnt wrapper; it uses preprocessing plus Brotli-compressed table streams, which is wonderful on the wire and bad news if you want to consume it yourself inside a lean WASM runtime. citeturn20view0turn37view1

### A narrow carve-out for pixel-display text

There is one narrow place where I would intentionally **not** use MSDF: if a label is meant to be an exact **retro pixel-display** treatment rather than a scalable outline font. `msdf-atlas-gen` itself distinguishes hard-mask / soft-mask / SDF / MSDF atlases and says only the distance-field families are scalable, while Chlumský classifies raster glyphs as the simplest method. If the art direction really means “preserve authored pixel steps,” a dedicated pre-baked bitmap or hard-mask atlas at the target size with `NEAREST` sampling can be the right answer for **that one style**, because the requirement has changed from scale-invariant crispness to deliberate texel preservation. That is a style carve-out, not the main engine text path. citeturn37view0turn44view0

## Spike plan and decision thresholds

The written RFC is already close enough that the remaining work should be a **measurement spike**, not another round of architectural intuition. The spike should answer five concrete questions.

First, measure **cold fixed-path time-to-glyph** on the actual baked asset: fetch time for `atlas.png` and `metrics.json`, JSON parse time, WASM init handoff time, `texImage2D` time, and first-draw stall. The atlas upload leg is inherited and should be measured locally rather than re-researched. The missing local variable is whether your final atlas lands at **256² or 512²** and how big the actual minified metrics blob is. fileciteturn0file0

Second, measure the **through-WASM steady-state** correctly. The important number is not just “how many glyphs exist in the font,” but **how many glyphs are emitted every frame**, because your seam uploads projected quads rather than static glyph geometry. Use the actual visible-label count. The quick arithmetic is: `96 bytes × active glyph count`. That means **20 glyphs ≈ 1.9 KB/frame**, **70 glyphs ≈ 6.7 KB/frame**, and **200 glyphs ≈ 19.2 KB/frame**. The threshold I would use is simple: if this path stays under roughly **10–15% of your total frame upload budget**, the correctness benefit of single-sourced projection dominates. If it climbs materially beyond that, you still should not drift projection into JS, but you should consider dirty-region updates, multiple label classes, or packing more labels into separate static/dynamic upload buckets. fileciteturn0file0

Third, add a **quality probe that actually matches the hard case**. Do not validate the text path with a large head-on billboard. Validate it with a **small, distant, oblique** sign on the curved road, because that is the case distance-field papers and blog posts most often undersell. The pass/fail rule should be: if the rendered sign spends meaningful screen time with effective `screenPxRange()` near or below **2**, or if thin features subjectively break up, you increase atlas resolution or widen `pxRange` before you reach for mipmaps. That threshold comes straight from the msdfgen guidance. citeturn16view0turn16view1

Fourth, explicitly probe the **derivatives fallback**. On browsers where `OES_standard_derivatives` is present, use the derivative-based shader path. On browsers where it is absent, switch to a uniform-range fallback and compare **camera-facing billboards** versus **flat road signs**. The threshold I would use is: if the visual delta is negligible for camera-facing labels, the fallback is good enough there; if it is visible on flat oblique signs, document that as an accepted fallback degradation rather than pretending the two paths are equivalent. citeturn18view0turn16view0

Fifth, close the **C5 measurement** with an exact local build. The RFC’s size claim is the one that most likely overstates MSDF’s wire efficiency. Build the real `msdf-atlas-gen` atlas from the actual resume strings, minify it, and compare it directly against an exact WOFF2 subset of the same codepoint set. The contract flips only if two conditions hold simultaneously: **the charset stops being fixed**, and **a runtime text path becomes cheap enough in practice to justify its extra complexity**. If only the wire-size claim flips while the charset remains fixed, the **pipeline recommendation does not flip**—the rationale does. citeturn20view0turn22view0turn37view0

## Per-claim verdicts

### C1

**Verdict: verified with a scope qualification.**

For a **fixed build-time charset**, pre-baked MSDF is the right primary path under your constraints. The atlas tool is explicitly designed to load a subset of glyphs from a font, generate distance fields, and emit a JSON/image pair offline. The runtime-generation alternative would have to redo that work every load and, if it wants the smallest wire asset, either consume **WOFF2** itself or fall back to a larger raw font subset. `msdfgen` and `msdf-atlas-gen` also make plain that the practical tooling story involves dependencies like FreeType/libpng/vcpkg on the generator side, which is exactly why this work belongs offline in your architecture. The only important qualification is this: **if the charset becomes dynamic, H2 and H3 re-enter, and H3 re-enters earlier than H2.** citeturn37view0turn37view1turn20view0turn31view0turn36view0

### C2

**Verdict: verified.**

The sharp-corner claim is well-supported. Chlumský’s thesis shows both the theory and the measured result: single-channel distance fields reconstruct smoothly but round corners, while multi-channel fields reconstructed by taking the **median of RGB** dramatically reduce sharp-corner error. Valve’s earlier paper independently describes the same limitation and explains that corners can be preserved by storing intersecting edges in more than one channel. This is precisely the reason MSDF exists. citeturn44view0turn15view0turn38view1turn10view0turn11view0turn37view1

### C3

**Verdict: partially verified, with one spike item.**

The first half is verified: distance fields **do alias under minification**, and thin features fail when the field resolution or effective on-screen range is too small. Green explicitly recommends widening the soft region under minification using derivatives, and the msdfgen README says AA has a high probability of failing when `screenPxRange()` drops below **2**. Chlumský also notes that very thin strokes cannot be encoded properly once they fall below about **two cells** across. citeturn10view0turn11view0turn16view0turn16view1turn38view3

The second half needs a careful wording change. I do **not** think you should say “mipmapping is the mitigation” as though it were settled. The evidence I found supports minification-aware AA and larger source range/resolution, but I did not find a primary source that cleanly blesses **ordinary box-filter mipmaps of encoded MSDF** as a correct default. My inference is that they are inherently lossy for MSDF, because the meaning-bearing quantity is a reconstructed per-fragment distance derived from channel relationships, not just an ordinary color. So the right report status is: **ordinary mipmapping of MSDF should be treated as a correctness-sensitive spike item, not as a presumed default fix.** citeturn10view0turn16view0turn16view1

### C4

**Verdict: partly refuted.**

I agree with the **choice**—keep the data path through WASM so `Camera::project` remains single-sourced—but I disagree with the current quantitative wording. On your seam, the projected glyph stream is **not** just a few hundred bytes at resume-scale text unless the visible text itself is tiny. The actual cost is **96 bytes per glyph**, so even one medium-length 3D label lands in the kilobytes per frame. That is still likely acceptable beside your existing upload traffic, but it should be described honestly. The modern interoperability literature also suggests that the bigger issue at the browser seam is **representation conversion and copying**, not simply “number of calls.” So the corrected claim should be: **through-WASM is preferred because it avoids projection drift and keeps seam complexity low, while its copy volume is acceptable for one or a few labels, but it is not literally negligible.** fileciteturn0file0 citeturn25view0turn36view4turn30view0

### C5

**Verdict: refuted as written, though the top-level pipeline does not flip.**

The evidence points the other way on wire size. WOFF2 is specifically optimized for compressed font delivery, and fontTools’ subsetter is specifically meant to carve a font down to the exact text or Unicode set you need. In this session, the named Inter proxy subset measured **5.8–6.8 KB** as WOFF2 and **7.7 KB** for printable ASCII 95. By contrast, even conservative distance-field atlas proxies landed in the **tens of kilobytes**, with decoded atlas residency at **256 KB** for 256² and **1.0 MB** for 512². That means the written “same order” claim should be replaced with something like: **the atlas is usually larger on wire than a fixed-subset WOFF2, sometimes by a lot, but the fixed baked-atlas path still wins overall because it eliminates runtime font work and keeps the runtime dependency surface at zero.** citeturn20view0turn22view0turn37view0

### C6

**Verdict: verified.**

This is the real hinge claim, and it holds. If the charset is fixed at build time, the fixed baked-atlas path dominates under your constraints. If it is dynamic, the recommendation changes. The first re-entry path is not WASM MSDF generation but **browser-native font loading and rasterization**, because the browser already knows how to load a webfont, measure text, and rasterize it to canvas. Only if dynamic scale invariance is itself non-negotiable should you pay the much higher complexity cost of H2. citeturn20view0turn31view0turn36view0turn36view1turn46view0

### C7

**Verdict: verified, with a stricter caveat than the RFC currently implies.**

`OES_standard_derivatives` is widely available on the WebGL 1 baseline and exposes the exact derivative primitives distance-field AA relies on. Chlumský’s own guidance distinguishes the two cases: for ordinary 2D usage, `screenPxRange()` can be a precomputed uniform, but for **3D perspective** where texture scale varies across the screen, derivatives are the recommended implementation. So CPU-supplied `pxRange` is a **real fallback**, but not a fully equivalent one for your oblique road-sign case. citeturn18view0turn18view1turn16view0turn16view1

## Bottom line

For the engine you described, the contract I would actually ship is:

**Fixed charset**
: **offline-baked POT MSDF atlas + JSON metrics; JS parses metrics and uploads atlas; WASM owns layout and all projection; JS only issues WebGL; MSDF sampled with `LINEAR`, not `NEAREST`; derivatives preferred for AA; no mipmaps by default.** citeturn37view0turn16view0turn18view0

**Dynamic charset**
: **browser-loaded WOFF2 via `FontFace`; browser rasterization to `OffscreenCanvas`/canvas atlas; JS hands numeric glyph metrics to WASM; WASM still owns projection.** Only escalate to runtime MSDF generation in WASM if dynamic text and MSDF-level scalability are both hard requirements and you explicitly accept a runtime dependency exception. citeturn20view0turn46view0turn36view1turn31view0turn36view0

That is close to the tentative decision in outcome, but different in rationale. The evidence says the fixed baked-MSDF path wins **despite** the font subset often being much smaller on the wire, not because the two are about the same size.