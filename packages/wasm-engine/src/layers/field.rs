//! `struct FieldLayer` and its whole `impl`: the textured ground beside the road — its spans, its own
//! atlas grid, the per-frame emit with its draw buckets, and the reused vertex store. A track with no field
//! spans has no field layer. It reads the core and no other layer (lib-core-and-layers).

use crate::camera::Camera;
use crate::base::consts::FIELD_FLOATS_PER_VERTEX;
use crate::base::atlas::AtlasGrid;
use crate::layers::field::schema::FieldSpan;
use crate::core::Core;
use crate::base::atlas::grid_cell_uv;
use crate::route::sample::{cursor_advance, sample_between};
use self::mesh::{emit_field_trapezoid, field_tile_anchor, max_field_floats, span_strip_range};
use crate::route::track::TrackPoint;
pub(crate) mod mesh;
pub(crate) mod schema;
pub(crate) mod wire;

pub struct FieldLayer {
    /// The textured-ground field spans (engine-scenery-field.v1), validated + sorted by `start` at
    /// construction, immutable thereafter. `pub`: not a JS type; Rust-public so
    /// `tests/` can assert the validated/resolved result.
    pub spans: Vec<FieldSpan>,
    /// Reused per-frame FIELD vertex scratch for the zero-copy field upload (`fill_field_and_view`),
    /// sized once at construction to `max_floats`, so it never reallocates ⇒ the `Float32Array::view`
    /// keeps a stable backing pointer (the road layer’s `vbuf` twin). `pub`: not a JS type;
    /// Rust-public so `tests/` can assert against it.
    pub vbuf: Vec<f32>,
    /// Per-texture draw buckets `[texture_id, start_vertex, count, …]` from the LAST `fill_field_*` —
    /// cached so `field_draw_ranges()` need not re-emit (a re-emit would re-allocate a field-sized `Vec`
    /// every frame, the GC churn zero-copy kills). VALID ONLY after a `fill_field_*` for the current
    /// position; empty before the first fill. Reused (cleared + refilled), never reallocated.
    pub ranges: Vec<u32>,
    /// v1.1 (scenery-atlas-cells) — ATLAS-CELL field draw buckets from the last `fill_field_*`: a flat
    /// `[u0, v0, u1, v1, start_vertex, count]` per atlas-cell span (f32 — the text draw ranges' index-as-f32
    /// idiom). The renderer sets `u_cellRect = [u0,v0,u1,v1]`, binds the field's OWN atlas, and fract-tiles.
    /// Empty for a file-only scene ⇒ byte-identical (the file `ranges` path is untouched).
    pub atlas_ranges: Vec<f32>,
    /// `max_field_floats(samples, spans.len())` — the field's per-frame worst case, computed once
    /// at construction. Sizes `vbuf` AND the GL field store (`max_field_draw_bytes`).
    pub(crate) max_floats: usize,
    /// v1.2 (field-owned atlas) — the grid an ATLAS-CELL field span's `sprite`/`cell_span` index into.
    /// Independent of `scenery.atlas` (E5/E6, layers/field/schema.rs) — set once at construction (`from_parts`),
    /// immutable thereafter. `None` ⇒ no atlas-cell field draws this frame (the file-tile path is
    /// unaffected). Private: not a JS type, read only by the per-frame field-atlas emit.
    atlas: Option<AtlasGrid>,
}

impl FieldLayer {
    /// `None` when the track has no field spans. The spans and the atlas arrive validated (E1–E6, in
    /// `Engine::from_parts`, where the order of the checks decides which error a config reports).
    pub(crate) fn new(
        core: &Core,
        spans: Vec<FieldSpan>,
        atlas: Option<AtlasGrid>,
    ) -> Option<FieldLayer> {
        if spans.is_empty() {
            return None;
        }
        // Store sized at construction — TRUE parity with the road's zero-copy seam, because the spans are
        // construction-known (engine-scenery-field.v1 §2).
        let max_floats = max_field_floats(&core.samples, spans.len());
        Some(FieldLayer {
            vbuf: Vec::with_capacity(max_floats),
            ranges: Vec::new(),
            atlas_ranges: Vec::new(),
            max_floats,
            atlas,
            spans,
        })
    }

    /// The body of `Engine::field_draw_ranges`, whose doc states the contract.
    pub(crate) fn draw_ranges(&self) -> Vec<u32> {
        self.ranges.clone()
    }

    /// The body of `Engine::field_atlas_draw_ranges`, whose doc states the contract.
    pub(crate) fn atlas_draw_ranges(&self) -> Vec<f32> {
        self.atlas_ranges.clone()
    }

    /// Emit the textured-ground field for this frame, GROUPED by `texture_id` (ascending) so each
    /// ground texture is one contiguous, separately-drawable bucket (`ranges`: [id, start, count] per
    /// non-empty bucket). Rides the SAME visible window + strips as the road (`visible_window`), so
    /// the field's inner edge re-emits the road's own edge corners (watertight). Per id × strip ×
    /// span-of-that-id × side: cut the strip to the span's half-open `[start, end)` (merge-safe via
    /// `sample`) and emit one trapezoid. Single-texture is one bucket ⇒ byte-identical to ungrouped.
    pub(crate) fn emit(
        &self,
        core: &Core,
        buf: &mut Vec<f32>,
        ranges: &mut Vec<u32>,
        atlas_ranges: &mut Vec<f32>,
    ) {
        let player = core.sample(core.position);
        let cam = core.camera_at(&player);
        let tile_anchor = field_tile_anchor(player.surface_length);

        let Some(window) = core.visible_window() else {
            return;
        };

        // Emit buckets in ASCENDING texture_id (each id = one contiguous draw bucket) WITHOUT the old
        // per-frame `ids` Vec (collect + sort + dedup) — emit-hotpath-bounds §③: track the last id emitted
        // and find the next-larger present id by a single `min`. ZERO per-frame allocation; `buf` + `ranges`
        // are byte-identical to the old sort-then-filter (same ascending order, same within-id span order).
        // O(D·S) like the old per-id filter (D, S tiny ⇒ the alloc was the only realistic cost; a counting
        // sort would need a reusable scratch threaded through the `&self` emit for a sub-negligible compare
        // saving — not worth the plumbing, §③ rationale).
        let mut last: Option<u32> = None;
        loop {
            // The next distinct id strictly greater than `last` (None ⇒ the smallest) — the ascending walk.
            let next = self
                .spans
                .iter()
                .filter(|s| s.sprite.is_none()) // FILE spans only; ATLAS-CELL spans emit in the loop below
                .map(|s| s.texture_id)
                .filter(|&id| last.is_none_or(|l| id > l))
                .min();
            let Some(texture_id) = next else { break };
            last = Some(texture_id);

            let bucket_start = (buf.len() / FIELD_FLOATS_PER_VERTEX) as u32;
            // The id-filter runs ONCE per id (not per strip); each span walks only the strips it covers
            // (emit_span → span_strip_range), not the whole window. Within-id order = `spans` order.
            for span in self
                .spans
                .iter()
                .filter(|s| s.sprite.is_none() && s.texture_id == texture_id)
            {
                self.emit_span(core, buf, &cam, span, window, tile_anchor);
            }
            let count = (buf.len() / FIELD_FLOATS_PER_VERTEX) as u32 - bucket_start;
            if count > 0 {
                ranges.extend_from_slice(&[texture_id, bucket_start, count]);
            }
        }

        // ── ATLAS-CELL buckets (`sprite` set): one bucket per span, carrying its fields-atlas sub-rect
        // [u0,v0,u1,v1] (grid_cell_uv on `self.atlas` — the objects' UV twin, against its OWN grid
        // rather than scenery's) + [start, count] as f32 (the text draw ranges' index-as-f32 idiom). The verts
        // are the SAME stride-5 records file spans emit (only the FRAGMENT differs — fract-tile vs REPEAT),
        // so `max_floats` is unchanged. NO panic on the emit path: skip if the atlas is absent — E5
        // guarantees `sprite` set ⟹ `fields_atlas` present, so this `else continue` is the §3 fail-safe,
        // never taken in a validated engine.
        let atlas = self.atlas;
        for span in self.spans.iter().filter(|s| s.sprite.is_some()) {
            let (Some(sprite), Some(atlas)) = (span.sprite, atlas) else {
                continue;
            };
            let [u0, v0, u1, v1] = grid_cell_uv(sprite, span.cell_span, &atlas);
            let bucket_start = (buf.len() / FIELD_FLOATS_PER_VERTEX) as u32;
            self.emit_span(core, buf, &cam, span, window, tile_anchor);
            let count = (buf.len() / FIELD_FLOATS_PER_VERTEX) as u32 - bucket_start;
            if count > 0 {
                atlas_ranges.extend_from_slice(&[
                    u0,
                    v0,
                    u1,
                    v1,
                    bucket_start as f32,
                    count as f32,
                ]);
            }
        }
    }

    /// Emit one field span's trapezoids: the strips it covers × its side(s). Walks ONLY the contiguous
    /// `qi` sub-range the span overlaps (`span_strip_range`), not the whole window; each strip is cut to
    /// the span's half-open `[start, end)` (merge-safe via `sample`) then handed to `emit_field_trapezoid`.
    /// The bucket caller (`emit`) orders by `texture_id`; within a span this emits near→far.
    fn emit_span(
        &self,
        core: &Core,
        buf: &mut Vec<f32>,
        cam: &Camera,
        span: &FieldSpan,
        (w_lo, w_hi, start, end): (f32, f32, usize, usize),
        tile_anchor: f32,
    ) {
        // `end` is Some post-construction (resolve_and_validate_fields); unwrap_or(w_hi) is panic-free.
        let span_end = span.end.unwrap_or(w_hi);
        let (qi_lo, qi_hi) = span_strip_range(&core.samples[start..end], span.start, span_end);

        // Forward sample cursor (emit-hotpath-bounds §①), seeded ONCE per span (O(log N)) at the span's
        // effective start — every `cut_b`/`cut_t` below is ≥ this and the sequence is monotone
        // non-decreasing across the qi sweep, so `cursor_advance` only moves forward and lands on the same
        // bracket `partition_point` would ⇒ `sample_between` is byte-identical to the old per-strip
        // `core.sample(cut)`, minus the per-strip O(log N) search (now O(strips) per span). Monotone even
        // across a skipped strip: `cut_b(qi) ≥ cut_t(qi-1)` — both clamp `samples[start+qi-1].arc_length`
        // (one with `.min`, the other with `.max`), so the cut sequence never steps back.
        let span_lo = span.start.max(w_lo);
        let mut c = core.samples.partition_point(|p| p.arc_length <= span_lo);
        let materialize = |samples: &[TrackPoint], c: &mut usize, s: f32| -> TrackPoint {
            *c = cursor_advance(samples, *c, s);
            let hi = (*c).min(samples.len() - 1);
            sample_between(&samples[hi.saturating_sub(1)], &samples[hi], s)
        };

        for qi in qi_lo..=qi_hi {
            // strip qi = [samples[start+qi-1], samples[start+qi]], clamped to the window AND the span.
            let cut_b = core.samples[start + qi - 1]
                .arc_length
                .max(w_lo)
                .max(span.start);
            let cut_t = core.samples[start + qi].arc_length.min(w_hi).min(span_end);
            if cut_b >= cut_t {
                continue; // a boundary-touching strip contributes nothing
            }
            let bottom = materialize(&core.samples, &mut c, cut_b);
            let top = materialize(&core.samples, &mut c, cut_t);
            for &sign in span.side.signs() {
                emit_field_trapezoid(buf, cam, &bottom, &top, sign, tile_anchor);
            }
        }
    }
}
