# Code Review — rfc-engineconfig-decoder-529e462

**Scope** — subject `rfc-engineconfig-decoder-529e462`, mode `rfc`. 5 `.rs` files reviewed: `packages/wasm-engine/src/decode.rs`, `packages/wasm-engine/src/contract.rs`, `packages/wasm-engine/src/lib.rs`, `packages/wasm-engine/src/engine.rs`, `packages/wasm-engine/tests/decode_wasm_test.rs`. Date 2026-06-21. Build/config files excluded. Source PDFs present: `.claude/resources/1.pdf`, `2.pdf`, `3.pdf`.

**Methodology** — Hybrid review: cached `PRINCIPLES.md` triage across all five files, followed by a targeted PDF re-read only for the BLOCKING/borderline calls (Clean Code Ch.9/Ch.12/Ch.17, SICP §1.3). Calibration per CODE_REVIEW.md Part 0 — the book is the standard (existence + severity), this CLAUDE.md is the calibration baseline (deliberate idioms here); `AUTHOR_PROFILE.md`'s other-repo idiom list was NOT imported. Three findings survive an adversarial re-read; one §18 candidate was dropped as already-satisfied by the code.

**Findings**

| Principle | Reasoning | Proposed diff |
|---|---|---|
| `[DRY — Name the Combination §20]` · `[ADVISORY]` · `decode.rs:275-278,313-316,317-320` | The 4-token shape `opt_object(v, KEY)?.as_ref().map(T::decode).transpose()?` — "decode an OPTIONAL nested sub-object" — is hand-spelled at **three** sites (`fall`, `scenery`, `text`), differing only in the JS key and the per-struct decoder fn. The author already named the sibling abstraction one screen up: `decode_each` (line 160) is `fn decode_each<T>(arr, decode: impl Fn(&JsValue) -> Result<T, JsError>)` for the array case, so leaving the optional-object case inline 3× is an omission, not a deliberate asymmetry — which is also what clears the over-abstraction gate (the extracted `opt_decode` names a real concept one level down, not a tautology). FROM TEXT — Clean Code, Ch.17 Smells & Heuristics, **G5 Duplication, book p.290** ("clumps of identical code … should be replaced with simple methods"; "one of the most important rules") + SICP §1.3, **book pp.84-85** ("be alert to opportunities to identify the underlying abstractions … and generalize them" via a procedure parameterized by the operation that differs). Calibration: Part IV blesses *using* `.transpose()`, an orthogonal claim — this is the 3-site repetition left un-hoisted; §20 is a known [GAP] for this author, raising the weight. ADVISORY = §20's intrinsic tag; the diff is behavior-preserving (`Option<JsValue>` by value type-traces identically to each inline site). | Fix 1 ↓ |
| `[Intention-Revealing Names §18]` · `[ADVISORY]` · `contract.rs:94` | `SceneryObject.s` (line 94) and `TextLabel::Road { s }` (line 339) are single-letter struct/variant fields for arc-length — the pattern DO_AND_DONTS bans verbatim (`pub s: f32, // arc-length` → `pub arc_length: f32`), already resolved by this codebase's own canonical geometry type `TrackPoint.arc_length` (track.rs:65). `s` is convicted locally: its sibling fields `lateral`, `elevation_m`, `scale` are all spelled out, so spell-it-out is the local idiom and `s` is the inconsistent one. The wire-key defense is refuted by the decoder's own design — field name is decoupled from wire key (`elevation_m: opt_f32(v, "elevationM")`), so `arc_length: req_f32(v, "s")` keeps the wire key while spelling the field. `x`/`z` on `FallModifier`/`Camera` are NOT flagged — vec.rs establishes single letters as the settled idiom for coordinate *components*; the codebase draws the line at coordinate=letter, arc-length=spelled, and contract.rs honors the coordinate side. §18 is a [GAP] heat-map principle and contract.rs is a fresh file, not a settled decision. (from PRINCIPLES.md). Honesty: the rename ripples beyond contract.rs to in-file reads (257-259, 272, 471), decode.rs (192, 269), engine.rs (526, 670-671, 779, 821) — not a 1-line local fix. | Fix 2 ↓ |
| `[A Design Must Be Verifiable §8]` · `[ADVISORY]` · `engine.rs:695` (twin at :808 text road group) | The `:659` comment asserts a general rule — `total_cmp + a STABLE sort ⇒ equal-depth cards keep s-order ⇒ deterministic (§11)` — but all three ordering tests (`cards_emit_back_to_front…`, `cz_sort_orders_a_divergent_pair…`, text's `road_labels_emit_back_to_front…`) use **distinct** cz; the equal-cz tie the comment guarantees is never exercised. The tie is reachable and common: two cards at the same `s` with opposite `lateral` have `cz = (base−eye)·forward` differing only by `±L·(right·forward)`, and `right·forward = 0` (orthonormal, camera.rs:60-64) ⇒ **identical cz** (verified by construction) — the everyday "a sign on each side of the road at one station" scene. **Recalibrated framing (REFINE):** this is NOT a painter's-order *visual-correctness* boundary — same-s opposite-lateral cards land at opposite ndc_x and do not overlap, so emit order is composite-irrelevant. What breaks under a future `sort_unstable_by`/`partial_cmp().unwrap()` swap is **§11 byte-determinism**, which every headless gate misses and which FACT A/B make load-bearing. FROM TEXT — Clean Code Ch.9 Unit Tests, **book pp.131-132** ("there is a general rule hiding amidst the miscellaneous tests … That test is missing and would be a useful test to write") + Ch.12 Emergence, **book p.172** ("a system that cannot be verified should never be deployed"). Severity ADVISORY (not §8's intrinsic BLOCKING): code is correct today (stable sort + total_cmp), so the fix is a mutation-killed regression tripwire, not a code change — per the live-defect→BLOCKING / correct-today-gap→ADVISORY discriminator. Genuine coverage gap (Part III §8), not a test-style flag (assert-behind-`scenery_buffer()` is the deliberate strategy, Part IV). | Fix 3 ↓ |

---

**Fix 1** — DRY: hoist the optional-sub-object decode into `opt_decode` (the `decode_each` sibling).

```diff
--- a/packages/wasm-engine/src/decode.rs
+++ b/packages/wasm-engine/src/decode.rs
@@ -164,6 +164,14 @@ fn decode_each<T>(
     (0..arr.length()).map(|i| decode(&arr.get(i))).collect()
 }
 
+/// Decode an OPTIONAL nested sub-object through its `decode`: absent ⇒ `None`, present ⇒ `Some(decoded)`,
+/// short-circuiting on a decode `Err`. The `decode_each` sibling for the optional-object shape.
+fn opt_decode<T>(
+    obj: Option<JsValue>,
+    decode: impl Fn(&JsValue) -> Result<T, JsError>,
+) -> Result<Option<T>, JsError> {
+    obj.as_ref().map(decode).transpose()
+}
+
 // ── per-struct decoders (the inverse of the contract.rs shape; camelCase JS keys) ────────────────────
@@ -272,10 +280,7 @@ impl TextLabel {
                 color: f32_array::<3>(v, "color")?,
                 text: req_string(v, "text")?,
-                fall: opt_object(v, "fall")?
-                    .as_ref()
-                    .map(FallModifier::decode)
-                    .transpose()?,
+                fall: opt_decode(opt_object(v, "fall")?, FallModifier::decode)?,
             }),
@@ -310,14 +315,8 @@ impl EngineConfig {
             polyline: req_string(config, "polyline")?,
             elevation: opt_string(config, "elevation")?,
             fields: decode_each(&opt_array(config, "fields")?, FieldSpan::decode)?,
-            scenery: opt_object(config, "scenery")?
-                .as_ref()
-                .map(SceneryConfig::decode)
-                .transpose()?,
-            text: opt_object(config, "text")?
-                .as_ref()
-                .map(TextConfig::decode)
-                .transpose()?,
+            scenery: opt_decode(opt_object(config, "scenery")?, SceneryConfig::decode)?,
+            text: opt_decode(opt_object(config, "text")?, TextConfig::decode)?,
         })
     }
 }
```

**Fix 2** — Names: rename `s` → `arc_length` on `SceneryObject` and `TextLabel::Road` (consumers in decode.rs:192,269 and engine.rs:526,670-671,779,821 update with the rename, keeping the `"s"` wire key).

```diff
--- a/packages/wasm-engine/src/contract.rs
+++ b/packages/wasm-engine/src/contract.rs
@@ -91,8 +91,8 @@ pub struct Sprite {
 #[derive(Clone, Copy, Debug, PartialEq)]
 pub struct SceneryObject {
     /// arc-length along the road (m), `0 ≤ s ≤ track_length`.
-    pub s: f32,
+    pub arc_length: f32,
     /// SIGNED metres from the centreline (− left, + right; 0 = over the road).
     pub lateral: f32,
@@ -255,9 +255,9 @@ pub fn validate_scenery(
         // O4 — s within [0, track_length], and no NaN in s / lateral / elevation.
-        if obj.s.is_nan()
-            || obj.s < 0.0
-            || obj.s > track_length
+        if obj.arc_length.is_nan()
+            || obj.arc_length < 0.0
+            || obj.arc_length > track_length
             || obj.lateral.is_nan()
             || obj.elevation_m.is_nan()
         {
@@ -270,7 +270,7 @@ pub fn validate_scenery(
     // Sort by s — the per-frame window is then a binary-search slice (the road/field idiom). total_cmp
     // is a total order on f32 (NaN already rejected by O4), so the sort is deterministic.
-    scenery.objects.sort_by(|x, y| x.s.total_cmp(&y.s));
+    scenery.objects.sort_by(|a, b| a.arc_length.total_cmp(&b.arc_length));
     Ok(scenery)
 }
@@ -336,7 +336,7 @@ pub enum TextLabel {
     Road {
-        s: f32,
+        arc_length: f32,
         lateral: f32,
         elevation_m: f32,
@@ -469,11 +469,11 @@ pub fn validate_text(mut text: TextConfig, track_length: f32) -> Result<TextConfig, TextError> {
             TextLabel::Road {
-                s,
+                arc_length,
                 lateral,
                 elevation_m,
@@ -470,8 +470,8 @@
                 // T5 — s in [0, track_length], lateral / elevation finite.
-                if s.is_nan()
-                    || *s < 0.0
-                    || *s > track_length
+                if arc_length.is_nan()
+                    || *arc_length < 0.0
+                    || *arc_length > track_length
                     || lateral.is_nan()
                     || elevation_m.is_nan()
                 {
```

**Fix 3** — Verifiable: add a tripwire pinning the §11 byte-determinism of the equal-cz tie asserted at engine.rs:659.

```diff
--- a/packages/wasm-engine/tests/scenery_test.rs
+++ b/packages/wasm-engine/tests/scenery_test.rs
@@ // ── occlusion + back-to-front order on a BEND (where cz-order ≠ s-order) ──
+
+#[test]
+fn equal_cz_cards_keep_declaration_order_under_the_stable_sort() {
+    // The EQUAL-depth tie the back-to-front comment guarantees (`total_cmp + a STABLE sort ⇒
+    // equal-depth cards keep s-order`, emit_scenery_into:659) — never exercised by the distinct-cz
+    // ordering tests above. cz = (base − eye)·forward and right·forward = 0 (orthonormal), so two
+    // cards at the SAME s, OPPOSITE lateral tie EXACTLY on cz (a sign on each side of the road at one
+    // station). Their emit order is then decided SOLELY by the stable sort, which must preserve
+    // declaration order (validate_scenery's s-sort is stable for equal s). This pins §11 byte-
+    // DETERMINISM (the cards don't overlap on screen, so emit order is composite-irrelevant — it is
+    // determinism, not visual painter's order, at stake). Mutation-kill: a `sort_unstable_by` (here
+    // or in validate_scenery) is free to swap the pair ⇒ this flips.
+    let scenery = SceneryConfig {
+        atlas: MOCK_ATLAS,
+        sprites: vec![Sprite { sprite: 0, world_size: [4.0, 8.0] }],
+        objects: vec![
+            // DECLARED left-first; both at s=30 on the MOCK flat early straight (heading 0 ⇒
+            // right = (1,0,0)). |lateral| 8 ≫ half_w 2 ⇒ the LEFT card lives entirely at ndc_x < 0,
+            // the RIGHT at ndc_x > 0, so the first-emitted card's sign reveals the order.
+            SceneryObject { arc_length: 30.0, lateral: -8.0, sprite: 0, elevation_m: 0.0, scale: 1.0 },
+            SceneryObject { arc_length: 30.0, lateral:  8.0, sprite: 0, elevation_m: 0.0, scale: 1.0 },
+        ],
+    };
+    let mut engine = Engine::demo_with_scenery(scenery).expect("a valid config must build");
+    engine.position = 0.0;
+
+    // Precondition, documented INDEPENDENTLY: the two cards' cz are bit-equal (the tie is real).
+    let cam = Camera::at(&engine.sample(engine.position));
+    let cz = |lat: f32| {
+        let lp = engine.sample(30.0);
+        Vec3 { x: lp.center.x + lp.right_x() * lat, y: lp.center.y, z: lp.center.z + lp.right_z() * lat }
+            .sub(cam.pos).dot(cam.forward)
+    };
+    assert_eq!(cz(-8.0), cz(8.0), "same-s opposite-lateral cards must tie on cz (right·forward = 0)");
+
+    let buf = engine.scenery_buffer();
+    assert_eq!(buf.len(), 12 * STRIDE, "both cards visible ⇒ 12 verts");
+    // Winding BL first ⇒ vert 0's ndc_x carries the first-emitted card's side. Declaration order
+    // (left, then right) must survive the stable cz-sort ⇒ the LEFT card (ndc_x < 0) emits first.
+    assert!(
+        buf[0] < 0.0,
+        "equal-cz cards must keep declaration order (left first): first card ndc_x {} should be < 0",
+        buf[0],
+    );
+}
```

> Note: Fix 3 uses `arc_length:` in the fixture to compose with Fix 2; if Fix 2 is declined, the field stays `s:`. The `[s]`-vs-`[arc_length]` field name is the only coupling between the two.

**Verdict — SHIP WITH FIXES.** Zero BLOCKING, three ADVISORY; the diff is shippable, the fixes are quality + coverage. **Single most important fix: Fix 1 (§20 DRY in decode.rs)** — it is the only text-CONFIRMED finding, touches production decode code, addresses a known [GAP] for this author, and the repetition grows by one site with every future optional sub-object added to the contract. (Fix 3 is a close second — it protects a load-bearing §11/FACT-A-B determinism invariant that all headless gates currently miss.)

**Fidelity ledger**
- §20 DRY — Name the Combination (`decode.rs`): **FROM TEXT** — Clean Code, G5 Duplication, book p.290 (2.pdf pp.289-291); SICP §1.3, book pp.84-85 (3.pdf pp.84-85).
- §18 Intention-Revealing Names (`contract.rs:94`): **FROM CACHE** — PRINCIPLES.md §18 (Clean Code Ch.2 / Ch.17, no PDF re-read this finding).
- §8 A Design Must Be Verifiable (`engine.rs:695`): **FROM TEXT** — Clean Code Ch.9 Unit Tests, book pp.122-134 (esp. pp.131-132); Ch.12 Emergence, book pp.172-176 (2.pdf).

*Dropped on adversarial re-read: §18 searchable-names on `tests/decode_wasm_test.rs:18` (the `POLYLINE` const) — verdict DROP. Both cited principles (Clean Code "Use Searchable Names" book p.22-23; G25 book p.300-301) are already satisfied: `POLYLINE` IS the searchable named constant, the inlined literal is itself a long greppable string (opposite of the ungreppable `7`), the verbatim-JSON re-inlining is documented boundary fidelity, structurally unfixable inside Rust `r#"..."#` (no interpolation), and falls under G25's "self-explanatory code" carve-out. Harvest candidate for CODE_REVIEW.md Part IV (do-not-flag), Tiger to adjudicate.*
