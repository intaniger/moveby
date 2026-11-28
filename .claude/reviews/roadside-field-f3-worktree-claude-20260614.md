# Code Review — `roadside-field-f3-worktree`

**Scope.** Subject `roadside-field-f3-worktree`, mode **independent**, 5 `.rs`/`.ts` files reviewed: `packages/wasm-engine/src/lib.rs`, `packages/wasm-engine/tests/lib_test.rs`, `packages/engine-binding/src/webgl.ts`, `apps/web/app/page.tsx`, `apps/web/tests/webgl-buffer-upload.test.mts`. Date 2026-06-14. Build/config files excluded. PDFs present: `.claude/resources/{1,2,3}.pdf`.

**Methodology.** Hybrid cached `PRINCIPLES.md` triage + a targeted PDF re-read of every BLOCKING/borderline finding (Clean Code chs. 2/3/4/17; SICP §1.3), with each correctness claim reproduced against the live tree before assertion. Calibration per CODE_REVIEW.md Part 0 — the **book is the standard** (severity), **this CLAUDE.md is the calibration baseline** (what counts as a deliberate idiom here); `AUTHOR_PROFILE`'s other-repo idiom list was **not** imported. All seven candidate findings survived the adversarial re-read (zero DROPs); two were CONFIRMed, three REFINEd (book-anchor corrected, substance + fix unchanged), and two carry no verdict and are reported from cache.

> Track-C artifact (auto-launched workflow `wb0dgqtxp`, 12 agents). Reconcile/adjudicate/settle need Tiger — this is the producer half of `M_review`, halted before T9.

## Findings

| Principle | Reasoning | Proposed diff |
|---|---|---|
| `[Pick One Word / Standard Nomenclature]` · `[ADVISORY]` · `src/lib.rs:771-773` | The empty-polyline failure path throws English prose `JsError::new("from_parts: encoded polyline decoded to an empty track")` while **every** other seam error in this module is a short STABLE code (`ELEV_MISMATCH` :768; `FieldError::code()` :749/:779 → `FIELD_RANGE`/`FIELD_END`/`FIELD_WIDTH`/`FIELD_OVERLAP`). The five codes are an invented project lexicon stated in-tree at :757-758/:776 and page.tsx:7-8 (**T-3**: ".wasm carries no English prose"). `ENGINE_ERRORS` (page.tsx:9-19) holds exactly those 5 keys and none matches the prose — so a <2-point polyline shows the user **untranslated raw Rust**, and the `&'static str` ships in the `.wasm` data section (from_parts is reachable from `new()`), precisely what T-3 forbids. Book support is **analogical**: maps to *Pick One Word per Concept* and N3 *Use Standard Nomenclature* (Clean Code Ch. 2 + Ch. 17, PDF p.49-62; p.339-346). Because the book governs identifiers/lexicon, not FFI error-string *values*, on-point support is analogical → caps severity at ADVISORY; the **square** authority to flag is the project's own T-3 / CLAUDE.md ruling. The candidate's lead anchor *Use Searchable Names* was the wrong prong and is dropped. No test pins the string ⇒ fix unconstrained. | Fix 1 ↓ |
| `[Magic Number / G25]` · `[ADVISORY]` · `tests/lib_test.rs:355, 398` | Vert 5 of the field trapezoid (far inner corner) is read via bare flat indices `f[27]`/`f[29]` — i.e. `5*FIELD_FLOATS_PER_VERTEX+2`/`+4`. Verified against the emit (src/lib.rs:712-729). G25 reaches this on its non-self-describing line — "the term 'Magic Number' ... applies to any token that has a value that is not self-describing" (Clean Code Ch. 17, PDF p.331-333). The **vert 0** access `f[2]`/`f[4]` trivially equals the field offset and reads self-describing against the layout comment (so it is *not* flagged), whereas `27`/`29` collapse a 5×5 multiply into an opaque token. The file's dominant idiom is stride-named (`6 * FIELD_FLOATS_PER_VERTEX` :351/:384), so the fix is in-idiom. ADVISORY. | Fix 2 ↓ |
| `[DRY / Name the Combination]` · `[ADVISORY]` · `tests/lib_test.rs:583-599` (and the copy at 676-692) | The densest-`VIEW_DISTANCE`-window two-pointer sweep is copied **verbatim** into `dense_track_view_is_stable_and_fits_the_store` (583-599) and `dense_track_field_view_fits_the_field_store` (676-692); the ~14-line loop body is identical — the two differ only in the return. One algorithm at 2 sites ⇒ N-fold edit + error-of-omission risk on any window-definition change. The file's own idiom is shared helpers (`span`, `deployed`, `engine_with_field`); the *Dual Standard* relaxes efficiency in tests, never duplication. Fix is a test-local helper (`densest_window_start`), **not** making `max_window_quads` pub (the tests re-derive the window independently on purpose, so the store guard stays non-circular). **(from PRINCIPLES.md)** | Fix 3 ↓ |
| `[Searchable Name / G25 stride]` · `[ADVISORY]` · `webgl.ts:509` | `const STRIDE = 5 * FLOAT;` in `renderField()` hard-codes the bare `5` even though `lib.rs:44` defines `pub const FIELD_FLOATS_PER_VERTEX = 5` and the **road** path (:417) already uses the local-const idiom `const FLOATS_PER_VERTEX = 5`. Squarely on-point: *Use Searchable Names* (Clean Code Ch. 2, PDF p.53-54); the value recurs across road path, field path, and lib.rs. G25's self-explanatory carve-out fails: project-specific layout stride, not a universal constant. The field pass was **absent at the reviewed commit 4950d58** so was never adjudicated, though the identical concept was settled for the road path in prior track-C finding #7. ADVISORY. | Fix 4 ↓ |
| `[DRY / Name the Combination]` · `[ADVISORY]` · `webgl.ts:132` | The `depthNdc(float scale)` body is **byte-identical** in two shader-source strings — the road vertex shader (:49-51) and the new field vertex shader (:132-134). The author's comment flags it IDENTICAL and notes a **third** copy in Rust (`consts.rs:102-103`). Squarest §20 support: a multi-line **algorithm** duplicated within one module (Clean Code Ch. 3 DRY, PDF p.79-81; SICP §1.3, PDF p.67-69). The DASH-constant cross-shader duplication is **not** a blessing precedent: DASH is a GLSL-unimportable *scalar*, whereas `depthNdc` is fully reducible within one JS file via string concat. The candidate's scoped DROP of the `bindAttr`/`bind` closures + `createProgram` (irreducible two-pipeline structure) is correct calibration. ADVISORY; the **remedy is Tiger's call** — extracting GLSL into a JS const trades shader-source readability for DRY. | Fix 5 ↓ |
| `[No Commented-Out Code]` · `[ADVISORY]` · `webgl.ts:99` | `// float inStripe = step(abs(v_offset), 0.1 * v_scale);` is the pre-`smoothstep` stripe implementation left as a disabled statement directly above its live replacement (:100-102). Version control owns history; this is stale noise. Part IV's carve-out blesses only an *active dev-tuning toggle* and a *short forward-pointer TODO* — **not** a parked alternate **implementation** block (`step` hard edge vs `smoothstep` plateau). Prior zero-copy track-C (finding #8) adjudicated this exact line as §21 ADVISORY but routed it to adjustable-dash, so it was never fixed; this is an independent per-file pass ⇒ report it. **(from PRINCIPLES.md)** | <pre>--- a/packages/engine-binding/src/webgl.ts<br>+++ b/packages/engine-binding/src/webgl.ts<br>@@ -97,7 +97,6 @@ void main() {<br>     // Stripe: \|offset\| < 0.1 × scale ...<br>     // v_offset is in NDC space ...<br>-    // float inStripe = step(abs(v_offset), 0.1 * v_scale);<br>     float halfWidth  = 0.1 * v_scale;</pre> |
| `[Misleading Comment]` · `[ADVISORY]` · `tests/webgl-buffer-upload.test.mts:57-59` | The comment asserts present-tense behavior the code under test does not contain: :57-58 say "setFieldTexture probes for EXT_texture_filter_anisotropic ... texParameterf is never reached", but `setFieldTexture` (webgl.ts:471-489) calls **neither** `gl.getExtension` nor `gl.texParameterf`. The anisotropy path is an RFC-reserved F3 follow-up, not v1 code (roadside-field.md §Non-goals). The spy stub `getExtension:()=>null` (:59) is thus never invoked by the code it spies on. §21's named failure mode — "a programmer makes a statement in his comments that isn't precise enough to be accurate" (Clean Code Ch. 4 *Misleading Comments*, printed p.63). ADVISORY; fix REFINEs the comment to the blessed forward-pointer form rather than deleting the still-useful stub. | Fix 6 ↓ |

### Fix 1 — `src/lib.rs:771-773` (+ companion `apps/web/app/page.tsx`, out of scope, named for completeness)
```diff
--- a/packages/wasm-engine/src/lib.rs
+++ b/packages/wasm-engine/src/lib.rs
@@ -769,9 +769,8 @@ pub fn from_parts(
         let samples = integrate_track(&segments, SEGMENT_LENGTH);
         if samples.is_empty() {
-            return Err(JsError::new(
-                "from_parts: encoded polyline decoded to an empty track",
-            ));
+            // Short STABLE code, no .wasm prose (T-3) — apps/web translates it, like ELEV_MISMATCH.
+            return Err(JsError::new("TRACK_EMPTY"));
         }
```
```diff
--- a/apps/web/app/page.tsx        # companion: the new stable code needs a JS translation
+++ b/apps/web/app/page.tsx
@@ const ENGINE_ERRORS: Record<string, string> = {
   ELEV_MISMATCH:
     "Elevation channel does not match the polyline (one value per vertex required) — re-encode it; " +
     "a mismatched channel would attach slopes to the wrong edges.",
+  TRACK_EMPTY:
+    "The encoded polyline decoded to an empty track (need at least 2 points).",
   FIELD_RANGE: "A field span has an invalid range — need 0 ≤ start < end.",
```

### Fix 2 — `tests/lib_test.rs:354-355, 397-398` (slice off the named stride)
```diff
--- a/packages/wasm-engine/tests/lib_test.rs
+++ b/packages/wasm-engine/tests/lib_test.rs
@@ fn field_uv_foreshortens_not_affine() {
         // vert layout [ndc_x, ndc_y, scale, uScaled, vScaled]; vert 0 = inner_bottom, vert 5 = inner_top.
-        let (scale_b, v_scaled_b) = (f[2], f[4]);
-        let (scale_t, v_scaled_t) = (f[27], f[29]);
+        let near = &f[..FIELD_FLOATS_PER_VERTEX];           // vert 0 = inner_bottom
+        let far  = &f[5 * FIELD_FLOATS_PER_VERTEX..];       // vert 5 = inner_top
+        let (scale_b, v_scaled_b) = (near[2], near[4]);
+        let (scale_t, v_scaled_t) = (far[2], far[4]);
@@ fn field_corner_v_equals_the_track_geometry() {
         // vert 0 = inner_bottom (near), vert 5 = inner_top (far); recovered v = vScaled / scale.
-        let v_near = f[4] / f[2];
-        let v_far = f[29] / f[27];
+        let near = &f[..FIELD_FLOATS_PER_VERTEX];
+        let far  = &f[5 * FIELD_FLOATS_PER_VERTEX..];
+        let v_near = near[4] / near[2];
+        let v_far  = far[4] / far[2];
```

### Fix 3 — `tests/lib_test.rs` (extract one test-local helper, replace both copies)
```diff
--- a/packages/wasm-engine/tests/lib_test.rs
+++ b/packages/wasm-engine/tests/lib_test.rs
@@ mod zero_copy_seam {
     use super::*;
     use wasm_engine::consts::{NEAR_PLANE, VIEW_DISTANCE};
     use wasm_engine::{FieldSpan, Side, FIELD_FLOATS_PER_VERTEX};
+    use wasm_engine::track::TrackPoint;
+
+    // The sample index whose [arc(i), arc(i)+VIEW_DISTANCE) window packs the most samples — the same
+    // two-pointer sweep `max_window_quads` maximises over, re-derived here (independent of production
+    // sizing on purpose, so the store guard stays non-circular).
+    fn densest_window_start(samples: &[TrackPoint]) -> usize {
+        let (mut argmax_i, mut max_count, mut j) = (0usize, 0usize, 0usize);
+        for i in 0..samples.len() {
+            if j < i {
+                j = i;
+            }
+            while j < samples.len() && samples[j].arc_length < samples[i].arc_length + VIEW_DISTANCE {
+                j += 1;
+            }
+            if j - i > max_count {
+                max_count = j - i;
+                argmax_i = i;
+            }
+        }
+        argmax_i
+    }
@@ fn dense_track_view_is_stable_and_fits_the_store() {
-        // [14-line inline two-pointer sweep returning (argmax_i, max_count)]
-        let center = engine.samples[argmax_i].arc_length;
+        let argmax_i = densest_window_start(&engine.samples);
+        let center = engine.samples[argmax_i].arc_length;
@@ fn dense_track_field_view_fits_the_field_store() {
-        // [14-line inline two-pointer sweep returning s[argmax_i].arc_length]
+        let center = engine.samples[densest_window_start(&engine.samples)].arc_length;
```

### Fix 4 — `webgl.ts:509` (name the recurring stride, road-path idiom)
```diff
--- a/packages/engine-binding/src/webgl.ts
+++ b/packages/engine-binding/src/webgl.ts
@@ -506,8 +506,8 @@ private renderField(): void {
     // Field stride = FIELD_FLOATS_PER_VERTEX (5) — [ndc_x, ndc_y, scale, uScaled, vScaled].
     const FLOAT = 4;
-    const STRIDE = 5 * FLOAT;
+    const FIELD_FLOATS_PER_VERTEX = 5; // [ndc_x, ndc_y, scale, uScaled, vScaled] — see lib.rs layout
+    const STRIDE = FIELD_FLOATS_PER_VERTEX * FLOAT;
```

### Fix 5 — `webgl.ts` (single-source the GLSL depthNdc; remedy is Tiger's call)
```diff
--- a/packages/engine-binding/src/webgl.ts
+++ b/packages/engine-binding/src/webgl.ts
@@ before VERTEX_SHADER_SRC @@
+// Map perspective scale (CAMERA_DEPTH / cz) → NDC depth z ∈ [-1, 1]. Shared VERBATIM by the road and
+// field vertex shaders, fed the SAME u_scaleNear/u_scaleFar — single-sourced HERE so the two GLSL
+// copies cannot drift from each other (the Rust depth_ndc is the third copy).
+const DEPTH_NDC_GLSL = /* glsl */ `
+  float depthNdc(float scale) {
+    return clamp(-1.0 + 2.0 * (u_scaleNear - scale) / (u_scaleNear - u_scaleFar), -1.0, 1.0);
+  }`;
@@ road + field vertex shaders @@
-  float depthNdc(float scale) {
-    return clamp(-1.0 + 2.0 * (u_scaleNear - scale) / (u_scaleNear - u_scaleFar), -1.0, 1.0);
-  }
+  ${DEPTH_NDC_GLSL}
```

### Fix 6 — `tests/webgl-buffer-upload.test.mts:57-59` (REFINE the comment to forward-pointer form)
```diff
--- a/apps/web/tests/webgl-buffer-upload.test.mts
+++ b/apps/web/tests/webgl-buffer-upload.test.mts
@@ -54,9 +54,9 @@
     // texture plumbing (field pass + setFieldTexture)
     createTexture: () => ({}), texImage2D: () => {}, generateMipmap: () => {},
     texParameteri: () => {}, activeTexture: () => {},
-    // setFieldTexture probes for EXT_texture_filter_anisotropic; the spy has none, so it degrades to
-    // isotropic mipmaps (null) and texParameterf is never reached — matching a device without the ext.
-    getExtension: () => null,
+    // Stubbed null for the RESERVED F3 anisotropy follow-up (roadside-field §Non-goals): v1 setFieldTexture
+    // does NOT probe for EXT_texture_filter_anisotropic yet, so this is never called today — kept so the
+    // probe-and-degrade path stays green (a device without the ext) when F3 lands.
+    getExtension: () => null,
```

## Verdict

**SHIP WITH FIXES.** All seven findings are ADVISORY — none blocks. The single most important fix is **Fix 1** (`src/lib.rs:771-773`): it is the one finding with a *user-visible* and *T-3-violating* consequence — an empty/<2-point polyline currently shows the user untranslated raw Rust prose and compiles English text into the shipped `.wasm`, the exact thing the project's stable-code seam convention exists to prevent.

## Fidelity ledger

- **Fix 1** (§18 Pick One Word / N3, lib.rs:771-773) — **FROM TEXT**: Clean Code Ch. 2 + Ch. 17 N3 (PDF p.49-62; p.339-346). Square authority = project T-3 (analogical book support ⇒ ADVISORY cap).
- **Fix 2** (§18/G25, lib_test.rs:355/398) — **FROM TEXT**: Clean Code Ch. 17 G25 (PDF p.331-333).
- **Fix 3** (§20 DRY, lib_test.rs:583-599) — **FROM CACHE** (PRINCIPLES.md; ADVISORY).
- **Fix 4** (§18/§20, webgl.ts:509) — **FROM TEXT**: Clean Code *Use Searchable Names* (PDF p.53-54) + G25 (PDF p.331-332).
- **Fix 5** (§20 DRY, webgl.ts:132) — **FROM TEXT**: Clean Code Ch. 3 DRY (PDF p.79-81); corroborated SICP §1.3 (PDF p.67-69).
- **webgl.ts:99** (§21 commented-out code) — **FROM CACHE** (PRINCIPLES.md; ADVISORY).
- **Fix 6** (§21 misleading comment, test.mts:57-59) — **FROM TEXT**: Clean Code Ch. 4 *Misleading Comments* (printed p.63).
