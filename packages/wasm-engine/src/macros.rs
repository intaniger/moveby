//! Crate-internal codegen macros for the per-frame buffer/emit path. (`projects!` lives in `camera.rs`
//! — it's about `Camera::project`.) `macro_rules!` bodies resolve their paths at the CALL site, so this
//! module needs no imports: `Engine`, `js_sys`, `wasm_bindgen`, `extend_from_slice` all resolve where
//! each macro is invoked. Both are re-exported via `pub(crate) use` so callers `use crate::macros::…`.

/// Generate one pass's zero-copy seam as a `#[wasm_bindgen] impl Engine` block — the `*_draw_bytes`
/// getter (`max·4`), `fill_*_and_view` (refill, a debug-bound, then an `unsafe` `Float32Array::view`
/// aliasing the reused buffer), and `refill_*` (`mem::take` the buffer OUT so `emit` borrows `&self` + the
/// buffer disjointly — sidesteps E0502 — refill in place, move back; capacity retained ⇒ no realloc ⇒ the
/// view's backing pointer is stable). The view aliases WASM memory and is valid only until the next WASM
/// call that could grow it; `render()` uploads it (`bufferSubData`) on the very next line. Each invocation
/// passes `$why` — that pass's DISTINCT reason the bound holds (§C.1). Expanded as a whole impl + invoked
/// at module level: `#[wasm_bindgen]` rejects a macro CALL *inside* an impl, but accepts a macro that
/// EXPANDS TO a `#[wasm_bindgen] impl` (wasm-bindgen#3707). Two arms: 1-buffer (road, scenery) · field (+ `field_ranges`).
macro_rules! zero_copy_pass {
    ($getter:ident, $fill:ident, $refill:ident, $vbuf:ident, $max:ident, $emit:ident, $why:literal) => {
        #[wasm_bindgen]
        impl Engine {
            pub fn $getter(&self) -> usize {
                self.$max * 4
            }
            pub fn $fill(&mut self) -> js_sys::Float32Array {
                self.$refill();
                debug_assert!(
                    self.$vbuf.len() <= self.$max,
                    "zero-copy emit exceeded its store ({} > {}): {}",
                    self.$vbuf.len(),
                    self.$max,
                    $why
                );
                unsafe { js_sys::Float32Array::view(&self.$vbuf) }
            }
            pub(crate) fn $refill(&mut self) {
                let mut buf = std::mem::take(&mut self.$vbuf);
                buf.clear();
                self.$emit(&mut buf);
                self.$vbuf = buf;
            }
        }
    };
    ($getter:ident, $fill:ident, $refill:ident, $vbuf:ident, $ranges:ident, $max:ident, $emit:ident, $why:literal) => {
        #[wasm_bindgen]
        impl Engine {
            pub fn $getter(&self) -> usize {
                self.$max * 4
            }
            pub fn $fill(&mut self) -> js_sys::Float32Array {
                self.$refill();
                debug_assert!(
                    self.$vbuf.len() <= self.$max,
                    "zero-copy emit exceeded its store ({} > {}): {}",
                    self.$vbuf.len(),
                    self.$max,
                    $why
                );
                unsafe { js_sys::Float32Array::view(&self.$vbuf) }
            }
            pub(crate) fn $refill(&mut self) {
                let mut buf = std::mem::take(&mut self.$vbuf);
                let mut ranges = std::mem::take(&mut self.$ranges);
                buf.clear();
                ranges.clear();
                self.$emit(&mut buf, &mut ranges);
                self.$vbuf = buf;
                self.$ranges = ranges;
            }
        }
    };
    // Field-with-atlas-cell arm: TWO range caches — the file `$ranges` (texture_id buckets) AND the
    // atlas-cell `$atlas_ranges` (sub-rect buckets). Same disjoint-borrow `mem::take` dance, one more Vec.
    ($getter:ident, $fill:ident, $refill:ident, $vbuf:ident, $ranges:ident, $atlas_ranges:ident, $max:ident, $emit:ident, $why:literal) => {
        #[wasm_bindgen]
        impl Engine {
            pub fn $getter(&self) -> usize {
                self.$max * 4
            }
            pub fn $fill(&mut self) -> js_sys::Float32Array {
                self.$refill();
                debug_assert!(
                    self.$vbuf.len() <= self.$max,
                    "zero-copy emit exceeded its store ({} > {}): {}",
                    self.$vbuf.len(),
                    self.$max,
                    $why
                );
                unsafe { js_sys::Float32Array::view(&self.$vbuf) }
            }
            pub(crate) fn $refill(&mut self) {
                let mut buf = std::mem::take(&mut self.$vbuf);
                let mut ranges = std::mem::take(&mut self.$ranges);
                let mut atlas_ranges = std::mem::take(&mut self.$atlas_ranges);
                buf.clear();
                ranges.clear();
                atlas_ranges.clear();
                self.$emit(&mut buf, &mut ranges, &mut atlas_ranges);
                self.$vbuf = buf;
                self.$ranges = ranges;
                self.$atlas_ranges = atlas_ranges;
            }
        }
    };
}
pub(crate) use zero_copy_pass;

/// Push a quad's 4 UNIQUE corners once each, no duplication, in the winding BL,BR,TR,TL — the shared
/// single source of the 2-triangle winding for road/field/scenery/text, drawn via `ELEMENT_ARRAY_BUFFER`
/// + the static index pattern `[0,1,2,0,2,3]` (built once in TS, `buildQuadIndices`). Each caller
/// builds its own 4 vertex records (distinct strides, §C.1) and hands them here; only the winding order
/// centralizes. A macro (not a fn) so it inlines at every call site with no fn boundary. quad-index-buffer
/// RFC: the strangler-migration replacement for the retired `push_quad!` (6-record, BL,BR,TR,BL,TR,TL —
/// duplicated BL/TR for a non-indexed `drawArrays`), which every one of this macro's 4 call sites used
/// until Phase 7 (text, the last) landed.
macro_rules! push_quad4 {
    ($buf:expr, $bl:expr, $br:expr, $tr:expr, $tl:expr $(,)?) => {{
        for v in [$bl, $br, $tr, $tl] {
            $buf.extend_from_slice(v);
        }
    }};
}
pub(crate) use push_quad4;

#[cfg(test)]
mod tests {
    //! `push_quad4!` sanity — the macro is a literal 4-slice concat, so this pins its winding ORDER
    //! (BL,BR,TR,TL, matching the retired `push_quad!`'s first-3-plus-TL kept records — the emitted
    //! index pattern `[0,1,2,0,2,3]` depends on this order never silently reordering) at any stride.
    //! One stride-parameterized test covers all 4 passes' call sites (road 12, field/scenery/text 5).

    fn emits_corners_in_winding_order(bl: &[f32], br: &[f32], tr: &[f32], tl: &[f32]) {
        let mut buf = Vec::new();
        super::push_quad4!(buf, bl, br, tr, tl);
        let expected: Vec<f32> = [bl, br, tr, tl].into_iter().flatten().copied().collect();
        assert_eq!(
            buf, expected,
            "push_quad4! must emit exactly [bl, br, tr, tl], in that order, no duplication"
        );
    }

    #[test]
    fn road_stride_12() {
        let bl: Vec<f32> = (0..12).map(|i| i as f32).collect();
        let br: Vec<f32> = (12..24).map(|i| i as f32).collect();
        let tr: Vec<f32> = (24..36).map(|i| i as f32).collect();
        let tl: Vec<f32> = (36..48).map(|i| i as f32).collect();
        emits_corners_in_winding_order(&bl, &br, &tr, &tl);
    }

    #[test]
    fn field_scenery_text_stride_5() {
        let bl = [0.0, 1.0, 2.0, 3.0, 4.0];
        let br = [5.0, 6.0, 7.0, 8.0, 9.0];
        let tr = [10.0, 11.0, 12.0, 13.0, 14.0];
        let tl = [15.0, 16.0, 17.0, 18.0, 19.0];
        emits_corners_in_winding_order(&bl, &br, &tr, &tl);
    }
}
