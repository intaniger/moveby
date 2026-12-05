//! `struct TextLayer` and its whole `impl`: the road-anchored labels — their one-time glyph layout, the
//! per-frame emit and the draw ranges, and the reused vertex store. A track
//! with no text has no text layer. It reads the core and no other layer (lib-core-and-layers).

use crate::camera::Camera;
use crate::base::consts::{NEAR_PLANE, TEXT_FLOATS_PER_VERTEX, VERTS_PER_QUAD_INDEXED};
use crate::layers::text::schema::{TextConfig, TextError, validate_text};
use crate::core::Core;
use self::layout::{GlyphQuad, layout};
use crate::macros::push_quad4;
use crate::base::vec::Vec3;
pub(crate) mod layout;
pub(crate) mod schema;
pub(crate) mod wire;

/// A label after construction-time layout (engine-text.v1 §1): its road placement params + `u_color` +
/// the laid-out glyph quads. Quads are laid out ONCE in `TextLayer::new` at a canonical
/// `mpp = 1 / lineHeight`; the per-frame emit places (`base = C(s)+N(s)·lateral`), scales by
/// `height_m`, and projects.
struct LaidLabel {
    /// the label's road position — the cull and cz-sort anchor.
    s: f32,
    lateral: f32,
    elevation_m: f32,
    height_m: f32,
    color: [f32; 3],
    quads: Vec<GlyphQuad>,
}

/// A placed label after construction-time layout (lib-world-objects, Decision 2): the laid-out
/// glyph row. The record's per-frame `height` scales the row (the road label's canonical-mpp
/// convention — `new`), `alpha` tints the blend, and `color_r, color_g, color_b` colour it
/// (scene-wasm-handoff, decision 75); position and yaw arrive per frame too.
struct PlacedCard {
    quads: Vec<GlyphQuad>,
}

/// The validated + laid-out text state. Road labels and placed cards are cz-sorted back-to-front
/// per frame into ONE order (lib-world-objects, Decision 4).
struct TextData {
    labels: Vec<LaidLabel>,
    placed: Vec<PlacedCard>,
}

pub struct TextLayer {
    /// The validated + laid-out labels (engine-text.v1). Glyph LAYOUT runs once, in `new`; per frame the
    /// emit only places + projects. Private layer state.
    data: TextData,
    /// Reused per-frame TEXT vertex scratch for the zero-copy glyph upload (`fill_text_and_view`), sized
    /// once by `new` to `max_floats`, so it never reallocates ⇒ the `Float32Array::view` keeps a stable
    /// backing pointer (the scenery layer's `vbuf` twin). `pub`: not a JS type; Rust-public so `tests/` can
    /// assert against it.
    pub vbuf: Vec<f32>,
    /// Per-label text draw ranges `[start_vertex, count, r, g, b, …]` from the LAST `fill_text_*` —
    /// ONE 5-tuple per emitted label (all road-anchored / depth-tested since 1.1.0; `r,g,b` = the label's
    /// `u_color`). CACHED (a re-emit would re-allocate every frame, the
    /// GC churn zero-copy kills); VALID ONLY after a `fill_text_*`, empty before. `pub`:
    /// not a JS type; Rust-public so `tests/` can assert against it (the production getter is `text_draw_ranges`).
    pub ranges: Vec<f32>,
    /// `Σ labels (glyph_quads · VERTS_PER_QUAD_INDEXED · TEXT_FLOATS_PER_VERTEX)` — text's per-frame worst case
    /// (every label's every glyph visible at once), computed once by `new`. Sizes `vbuf` AND the GL text
    /// store (`max_text_draw_bytes`).
    pub(crate) max_floats: usize,
}

impl TextLayer {
    /// Validate (T-codes) the config against the route, lay out every label's glyph quads (ONCE,
    /// deterministically — §13) AND size text's zero-copy upload store: the SINGLE site for the
    /// `data` ↔ `max_floats` ↔ `vbuf` invariant (§1), shared by `Engine::from_parts` (the JS path) and
    /// `demo_with_text` (the `tests/` path). Every label lays out at the SAME canonical
    /// `mpp = 1 / lineHeight` (the "camera" convention, §4 — 1 m/line, unit-scale), NOT at its own
    /// `height_m`: the emit multiplies by the height (a road label's `height_m`, a placed label's
    /// value-block height), so both kinds share one layout rule, and a height of 0 (legal: "hidden") is
    /// an ordinary multiplier, never a division. The per-frame emit only places + projects. The store
    /// is sized to the per-frame worst case (every label's every glyph visible at once), so `vbuf`
    /// never reallocates ⇒ the `fill_text_and_view` `unsafe` view's backing pointer is stable (the
    /// scenery layer's `vbuf` twin).
    pub(crate) fn new(core: &Core, config: TextConfig) -> Result<TextLayer, TextError> {
        let validated = validate_text(config, core.track_length())?;
        let font = &validated.font;
        let labels: Vec<LaidLabel> = validated
            .labels
            .iter()
            .map(|label| LaidLabel {
                s: label.s,
                lateral: label.lateral,
                elevation_m: label.elevation_m,
                height_m: label.height_m,
                color: label.color,
                quads: layout(&label.text, &font.glyphs, font.base, 1.0 / font.line_height),
            })
            .collect();
        // lib-world-objects — the placed labels' glyph rows, laid out ONCE at the SAME canonical
        // mpp (the road-label convention documented above): the record's per-frame `height` scales
        // the row, so 0 is just "hidden" and never a division. Order = track order (Decision 7).
        let placed: Vec<PlacedCard> = validated
            .placed
            .iter()
            .map(|label| PlacedCard {
                quads: layout(&label.text, &font.glyphs, font.base, 1.0 / font.line_height),
            })
            .collect();
        // quad-index-buffer Phase 7: text emits 4 unique corners/glyph-quad via push_quad4!, not 6 —
        // this is also OQ2's resolved capacity formula (the Uint16 guard, Phase 8 JS, is the actual
        // protection against the 16,383-quad index cap; this sizing is unaffected by it).
        let max_floats = (labels.iter().map(|l| l.quads.len()).sum::<usize>()
            + placed.iter().map(|c| c.quads.len()).sum::<usize>())
            * VERTS_PER_QUAD_INDEXED
            * TEXT_FLOATS_PER_VERTEX;
        Ok(TextLayer {
            data: TextData { labels, placed },
            vbuf: Vec::with_capacity(max_floats),
            ranges: Vec::new(),
            max_floats,
        })
    }

    /// This layer's slice length in the frame's value block (lib-world-objects, Decision 7; the
    /// record grew to 9 in scene-wasm-handoff, decision 75): 9 per placed label
    /// (`x, y, z, yaw, height, alpha, color_r, color_g, color_b`; the record's `yaw` is radians —
    /// decision 115).
    pub(crate) fn value_len(&self) -> usize {
        self.data.placed.len() * 9
    }

    /// Validate this layer's slice of a would-be value block (lib-world-objects, Decision 8 —
    /// decisions 36 + 60, and 75): every value finite; a placed `height` below 0 rejected; an
    /// `alpha` outside 0..=1 rejected; a colour part outside 0..=1 rejected (the T4 colour bound,
    /// moved to the frame, never clamped). A `height` of 0 is LEGAL (it hides the sign). Returns the
    /// first bad value's index in the BLOCK (`base` + the offset into this slice). Pure — the entry
    /// validates BEFORE it copies (all-or-nothing).
    pub(crate) fn check_values(&self, values: &[f32], base: usize) -> Result<(), usize> {
        debug_assert_eq!(values.len(), self.value_len());
        for (i, record) in values.chunks_exact(9).enumerate() {
            let [x, y, z, yaw, height, alpha, color_r, color_g, color_b] = *record else {
                unreachable!("a placed label record is exactly 9 f32 (Decision 7's stride)");
            };
            let _ = (x, y, z, yaw);
            if !record[..4].iter().all(|v| v.is_finite()) {
                return Err(base + i * 9);
            }
            if !height.is_finite() || height < 0.0 {
                return Err(base + i * 9 + 4);
            }
            // `alpha` and the three colour parts: each finite and in 0..=1.
            for (j, share) in [alpha, color_r, color_g, color_b].into_iter().enumerate() {
                if !share.is_finite() || !(0.0..=1.0).contains(&share) {
                    return Err(base + i * 9 + 5 + j);
                }
            }
        }
        Ok(())
    }

    /// Emit this frame's glyph billboards (engine-text.v1) — TWO label kinds into ONE back-to-front
    /// order (lib-world-objects, Decision 4). **Road-frame labels** (byte-identical): culled to the
    /// `s` window, placed on the road frame `R = N(s)`. **Placed
    /// labels** (Decision 2): a LINEAR pass over `data.placed` — camera depth only, no `s` window
    /// (a placed label has no `s`; Q30 (a) — a sign past the track's end still draws)
    /// — its glyph row runs along its OWN right vector (the record's CLOCKWISE yaw, decision 34), and
    /// its `alpha` rides the per-label ranges tuple (road labels pass 1.0 — the blend is unchanged).
    /// Layout ran at construction (`new`); here we place, project, emit. A label whose `cz`
    /// leaves `[NEAR_PLANE, cull_max_cz]` — the engine's view distance's far bound — is dropped
    /// (object-far-cull.md; the scenery twin).
    pub(crate) fn emit(
        &self,
        core: &Core,
        values: &[f32],
        buf: &mut Vec<f32>,
        ranges: &mut Vec<f32>,
    ) {
        let text = &self.data;
        let cam = core.camera_at(&core.sample(core.position));
        // The engine's own far bound (object-far-cull.md's ONE name, derived from the view distance).
        let cull_max_cz = core.view_distance.cull_max_cz();

        // ── The road-frame part ── (engine-text.v1, byte-identical): culled by the `s` window —
        // it draws nothing when the player is past the track's end.
        let mut order = self.road_order(core, &cam);

        // ── The placed part ── (lib-world-objects, Decision 2). `check_values` has bounded every
        // value already (finite; `height` ≥ 0 — a 0 hides the sign; `alpha` and the colour parts in
        // 0..=1), so the pass reads them as found; the value entry (`adopt_value_block`) validated
        // all-or-nothing before any of them landed.
        for (index, card) in text.placed.iter().enumerate() {
            let record_at = index * 9;
            let record = &values[record_at..record_at + 9];
            let [x, y, z, yaw, height, alpha, color_r, color_g, color_b] = *record else {
                unreachable!("a placed label record is exactly 9 f32 (Decision 7's stride)");
            };
            if height == 0.0 {
                continue; // decision 36: a height of 0 is legal and hides the sign
            }
            let base = Vec3 { x, y, z };
            let cz = cam.depth(base);
            // The road path's camera-depth filter's twin (object-far-cull.md): NEAR_PLANE guards
            // the ÷scale blow-up, `cull_max_cz` the far side. Sound but incomplete — `emit_label`'s
            // per-glyph-corner check stays authoritative.
            if !(NEAR_PLANE..=cull_max_cz).contains(&cz) {
                continue;
            }
            // The glyph row's own right vector: right = (cos yaw, 0, −sin yaw) — N(s)'s twin at the
            // record's CLOCKWISE world yaw (decision 34), no facing flip (backface culling is off).
            let right = Vec3 {
                x: yaw.cos(),
                y: 0.0,
                z: -yaw.sin(),
            };
            order.push(TextOrderEntry::Placed {
                cz,
                card,
                base,
                right,
                height_scale: height,
                alpha,
                // A value of THIS frame (scene-wasm-handoff, decision 75): a colour that follows
                // an input animates.
                color: [color_r, color_g, color_b],
            });
        }

        // Back-to-front order (contract guar. 6): farthest label emitted first. A STABLE sort keeps
        // equal-depth entries in insertion order — road labels enter first (in `s` order), placed
        // labels second (in track order) ⇒ ties are deterministic (§11).
        order.sort_by(|a, b| b.cz().total_cmp(&a.cz()));
        for entry in &order {
            emit_label(buf, ranges, &cam, entry);
        }
    }

    /// The road-frame labels' unsorted order entries (engine-text.v1, moved verbatim by Phase 3's
    /// merge): the `s` window's in-view slice, camera-cull-filtered. EMPTY when the player is past the
    /// track's end or nothing is in the window — the placed part still runs (Q30 (a)). One small
    /// per-frame Vec over the in-view labels.
    fn road_order<'a>(&'a self, core: &Core, cam: &Camera) -> Vec<TextOrderEntry<'a>> {
        let text = &self.data;
        // The engine's own far bound (object-far-cull.md's ONE name, derived from the view distance).
        let cull_max_cz = core.view_distance.cull_max_cz();
        let Some((w_lo, w_hi, _, _)) = core.visible_window() else {
            return Vec::new(); // no road window (player past the track end) ⇒ no road label visible
        };

        // Cull to the visible window — `text.labels` is s-sorted at construction (`validate_text`, the
        // scenery precedent), so this is a binary-search slice instead of a linear scan over every
        // declared label. `w_lo` is ahead of the player, so a label behind the player never enters.
        let lo = text.labels.partition_point(|l| l.s <= w_lo);
        let hi = text.labels.partition_point(|l| l.s < w_hi);

        // The pass blends with depthMask off, so a later draw composites over an earlier ⇒ emit farthest
        // first. (cz, label, base, R = N(s), height_scale) — one small per-frame Vec over the in-view labels.
        let mut order: Vec<TextOrderEntry> = Vec::new();
        for label in &text.labels[lo..hi] {
            // T4: a height of 0 is legal and hides the label.
            if label.height_m == 0.0 {
                continue;
            }
            let lp = core.sample(label.s);
            let base = Vec3 {
                x: lp.center.x + lp.right_x() * label.lateral,
                y: lp.center.y + label.elevation_m,
                z: lp.center.z + lp.right_z() * label.lateral,
            };
            // Camera-relative far cull (object-far-cull.md) AND near-clip cull — the scenery
            // `.filter(cz >= NEAR_PLANE && cz <= cull_max_cz)` twin, just expressed as a `continue` since
            // this loop isn't an iterator chain. The near half guards against `scale = CAMERA_DEPTH / cz`
            // blowing up as cz→0⁺ (a glyph corner splaying into a screen-spanning wedge instead of
            // vanishing) — the vertex shader has no such guard for text (text stayed CPU-projected in the
            // scenery-only project-in-shader cut). Computed before the `r`/push so a dropped label skips
            // the rest of its work too.
            let cz = cam.depth(base);
            if !(NEAR_PLANE..=cull_max_cz).contains(&cz) {
                continue;
            }
            // R = N(s) = right(s) = (cos θ, −sin θ): the scenery sprite frame verbatim (no facing flip —
            // backface culling is off, so the approaching driver reads the row, u0 landing screen-left).
            let r = Vec3 {
                x: lp.right_x(),
                y: 0.0,
                z: lp.right_z(),
            };
            order.push(TextOrderEntry::Road {
                cz,
                label,
                base,
                right: r,
                // The quads are baked at the canonical unit, so the height is a direct multiplier.
                height_scale: label.height_m,
            });
        }
        order
    }
}

/// One label's per-frame sort-order entry (`TextLayer::emit`'s `order`, lib-world-objects Phase 3).
/// Road-frame labels carry the laid-out label + its base/right/height; placed labels carry the
/// laid-out card + the record's base/right/height/alpha/colour. Both kinds emit through the ONE
/// `emit_label` tail.
enum TextOrderEntry<'a> {
    Road {
        cz: f32,
        label: &'a LaidLabel,
        base: Vec3,
        right: Vec3,
        height_scale: f32,
    },
    Placed {
        cz: f32,
        card: &'a PlacedCard,
        base: Vec3,
        right: Vec3,
        height_scale: f32,
        alpha: f32,
        color: [f32; 3],
    },
}

impl TextOrderEntry<'_> {
    /// The back-to-front sort key: `cz = (base − eye)·forward` — the buffer's OWN depth metric
    /// (`forward.y = 0` ⇒ height-independent), not Euclidean distance (contract guar. 6).
    fn cz(&self) -> f32 {
        match self {
            TextOrderEntry::Road { cz, .. } | TextOrderEntry::Placed { cz, .. } => *cz,
        }
    }
}

/// Emit one label's glyph quads at its billboard frame `(base, right)` with world-up `U` — one quad
/// per visible glyph (4 unique corners × the 5-float stride via `push_quad4!`), then record the
/// label's draw range `[start, count, r, g, b, a]` — the `u_color` uniform now carries the record's
/// `alpha` (a road label passes 1.0, so its blend is byte-identical). A glyph corner behind the
/// camera drops the whole glyph quad (the all-or-nothing road/scenery quad cull); a label that
/// emits ≥ 1 quad appends its range. UV winding matches scenery: TOP corners carry v0 (atlas top),
/// BOTTOM v1 (unflipped upload). A free fn in this file — it needs `TextOrderEntry`, which is
/// private to this layer.
fn emit_label(
    buf: &mut Vec<f32>,
    ranges: &mut Vec<f32>,
    cam: &Camera,
    entry: &TextOrderEntry,
) {
    let (quads, color, base, r, height_scale, alpha) = match entry {
        TextOrderEntry::Road {
            label,
            base,
            right,
            height_scale,
            ..
        } => (&label.quads, label.color, base, right, *height_scale, 1.0_f32),
        TextOrderEntry::Placed {
            card,
            base,
            right,
            height_scale,
            alpha,
            color,
            ..
        } => (&card.quads, *color, base, right, *height_scale, *alpha),
    };
    const U: Vec3 = Vec3 {
        x: 0.0,
        y: 1.0,
        z: 0.0,
    }; // world up — the glyph row stands vertical
    let start = (buf.len() / TEXT_FLOATS_PER_VERTEX) as f32;
    for q in quads {
        // A local glyph corner (dx along R, dy along U, both at the canonical 1 m line) → world. The
        // height scales the row UNIFORMLY, applied to `dx`/`dy` FIRST (the operation order the
        // goldens record).
        let corner = |dx: f32, dy: f32| {
            let (dx, dy) = (dx * height_scale, dy * height_scale);
            Vec3 {
                x: base.x + r.x * dx + U.x * dy,
                y: base.y + r.y * dx + U.y * dy,
                z: base.z + r.z * dx + U.z * dy,
            }
        };
        let glyph_corners = [
            corner(q.dx_l, q.dy_b),
            corner(q.dx_r, q.dy_b),
            corner(q.dx_r, q.dy_t),
            corner(q.dx_l, q.dy_t),
        ];
        // Per-CORNER near-clip cull — the scenery `corners.iter().any(cz < NEAR_PLANE)` twin. The label-level
        // `cz` check in `TextLayer::emit` only guards the label's BASE point; a long label's glyphs run far
        // along `r` (= N(s), not generally ⊥ cam.forward on a bend), so a glyph many characters into the row
        // can have a corner cz well below the base's even when the base cleared NEAR_PLANE. Drop just this
        // glyph quad (the existing per-glyph granularity), not the whole label.
        if glyph_corners.iter().any(|c| cam.depth(*c) < NEAR_PLANE) {
            continue;
        }
        let Some((p_bl, p_br, p_tr, p_tl)) = crate::projects!(
            cam,
            (
                glyph_corners[0],
                glyph_corners[1],
                glyph_corners[2],
                glyph_corners[3],
            )
        ) else {
            continue; // a glyph corner behind the camera ⇒ drop this glyph quad
        };
        // record = [ndc_x, ndc_y, scale, uScaled, vScaled]; the fragment ÷scale recovers (u, v) — the
        // scenery/field ÷scale idiom. quad-index-buffer Phase 7 (the LAST push_quad! call site): 4
        // unique corners (BL, BR, TR, TL) via push_quad4!.
        let vert =
            |(x, y, scale): (f32, f32, f32), u: f32, v: f32| [x, y, scale, u * scale, v * scale];
        push_quad4!(
            buf,
            &vert(p_bl, q.u0, q.v1),
            &vert(p_br, q.u1, q.v1),
            &vert(p_tr, q.u1, q.v0),
            &vert(p_tl, q.u0, q.v0),
        );
    }
    let count = (buf.len() / TEXT_FLOATS_PER_VERTEX) as f32 - start;
    if count > 0.0 {
        ranges.extend_from_slice(&[start, count, color[0], color[1], color[2], alpha]);
    }
}
