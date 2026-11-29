//! `struct TextLayer` and its whole `impl`: the road-anchored labels — their one-time glyph layout, the
//! per-frame emit with the two value resolvers and the draw ranges, and the reused vertex store. A track
//! with no text has no text layer. It reads the core and no other layer (lib-core-and-layers).

use crate::camera::Camera;
use crate::base::consts::{
    CULL_MAX_CZ, CULL_PAST_MARGIN_M, NEAR_PLANE, TEXT_FLOATS_PER_VERTEX, VERTS_PER_QUAD_INDEXED,
};
use crate::anim::schema::{
    ShapeVar, TextAnimation, TextPropKind, TextShape, SHAPE_DOMAIN_SAMPLES,
    SHAPE_POSITION_SAMPLES,
};
use crate::layers::text::schema::{TextConfig, TextError, validate_text};
use crate::core::Core;
use crate::base::expr::{eval_expr, span_over};
use self::layout::{GlyphQuad, layout};
use crate::macros::push_quad4;
use crate::anim::spring::{chain_boundaries, eval_chain, s_reach};
use crate::base::vec::Vec3;
pub(crate) mod layout;
pub(crate) mod schema;
pub(crate) mod wire;

/// A label after construction-time layout (engine-text.v1 §1/§8): its road placement params + `u_color` +
/// the optional §8 animation specs + the laid-out glyph quads.
/// Quads are laid out ONCE in `TextLayer::new` at the
/// AUTHORED `mpp = height_m / lineHeight`; the per-frame emit places (`base = C(s)+N(s)·lateral`), resolves
/// the distance springs (an animated `heightM` re-scales the quads), and projects.
struct LaidLabel {
    /// authored `s` — the cull / cz-sort / driver ANCHOR (an animated `s` renders off it, §8).
    s: f32,
    /// authored constants — the spring rest values + the resolve konsts.
    lateral: f32,
    elevation_m: f32,
    height_m: f32,
    color: [f32; 3],
    /// §8 — per-property distance spring/keyframe, `boundaries` filled
    /// by `TextLayer::new`. None ⇒ all constant.
    animate: Option<TextAnimation>,
    /// §8 — equation-shaped positional props (s/lateral/elevationM) + the shared distance `t` track. None ⇒ none.
    shape: Option<TextShape>,
    quads: Vec<GlyphQuad>,
}

/// A placed label after construction-time layout (lib-world-objects, Decision 2): the laid-out
/// glyph row + its colour. The record's per-frame `height` scales the row (the road label's
/// canonical-mpp convention — `new`), `alpha` tints the blend; position and yaw arrive per frame.
struct PlacedCard {
    quads: Vec<GlyphQuad>,
    color: [f32; 3],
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
    /// The max |rendered_s − anchor_s| over `s`-animated text labels
    /// (the scenery layer's `max_s_displacement` twin),
    /// computed once by `new`. The emit's anchor-keyed cull window widens by this so a label whose `s`
    /// spring moved it into view isn't dropped ("fixed anchor, render moves"). 0 ⇒ no `s`-animation.
    max_s_displacement: f32,
}

impl TextLayer {
    /// Validate (T-codes) the config against the route, lay out every label's glyph quads (ONCE,
    /// deterministically — §13) AND size text's zero-copy upload store: the SINGLE site for the
    /// `data` ↔ `max_floats` ↔ `vbuf` invariant (§1), shared by `Engine::from_parts` (the JS path) and
    /// `demo_with_text` (the `tests/` path). Every label lays out at the SAME
    /// canonical `mpp = 1 / lineHeight` (the "camera" convention, §4 — 1 m/line, unit-scale) — NOT at its own
    /// `height_m`, since `height_m` (2026-08-05, Tiger's call: the O5 `scale` precedent) is now legal at 0
    /// ("starts hidden"), and baking a per-label mpp off it would freeze a 0-authored label's quads at
    /// permanent zero size, un-recoverable by any later animation. Baking a fixed unit size instead and
    /// letting the per-frame `height_scale` (`emit`) do ALL the sizing means "how big" is decided
    /// fresh every frame from the RESOLVED height — 0 is then just an ordinary multiplier (a degenerate,
    /// harmless zero-size quad, the O5 scale precedent again), never a division. Byte-identical for every
    /// PRE-EXISTING (nonzero, static-or-animated) label: `dx_px · (1/lineHeight) · resolved` is the same
    /// product as the old `dx_px · (height_m/lineHeight) · (resolved/height_m)` — same 3 factors, different
    /// grouping. The per-frame emit only places + projects.  The store is sized to the per-frame worst case
    /// (every label's every glyph visible at once), so `vbuf` never reallocates ⇒ the `fill_text_and_view`
    /// `unsafe` view's backing pointer is stable (the scenery layer's `vbuf` twin).
    pub(crate) fn new(core: &Core, config: TextConfig) -> Result<TextLayer, TextError> {
        let validated = validate_text(config, core.track_length())?;
        let font = &validated.font;
        let labels: Vec<LaidLabel> = validated
            .labels
            .iter()
            .map(|label| {
                let mpp = 1.0 / font.line_height; // canonical unit — see the doc comment above
                let quads = layout(&label.text, &font.glyphs, font.base, mpp);
                // §8 — precompute each animated chain's per-boundary state ONCE (the `SceneryLayer::new` grain: a pure
                // fn of the immutable spec, so emit stays &self). The n=1 two-state gets boundaries[0]=(from,0),
                // byte-identical. TextAnimation is Copy ⇒ this copies the spec off the config.
                let mut animate = label.animate;
                if let Some(anim) = &mut animate {
                    for kind in TextPropKind::ALL {
                        if let Some(spring) = anim.get_mut(kind) {
                            spring.boundaries = chain_boundaries(spring);
                        }
                    }
                }
                LaidLabel {
                    s: label.s,
                    lateral: label.lateral,
                    elevation_m: label.elevation_m,
                    height_m: label.height_m,
                    color: label.color,
                    animate,
                    shape: label.shape.clone(),
                    quads,
                }
            })
            .collect();
        // §8 — the cull margin for `s`-animated labels: max |rendered_s − anchor| (the scenery `s_reach` twin,
        // read AFTER the boundary fill above — `s_reach` samples `eval_chain`, which reads `boundaries`).
        let spring_reach = labels
            .iter()
            .filter_map(|l| Some(s_reach(l.animate.as_ref()?.s.as_ref()?, l.s)))
            .fold(0.0_f32, f32::max);
        // §8 — a SHAPED `s` also renders off its anchor: widen by max |f(vᵢ) − s| over the T8-validated grid
        // (`span_over` is the sampler behind `finite_over`, re-run for its extrema). Single-channel (T8) ⇒ no
        // label carries BOTH an `s` spring and an `s` shape, but different labels may — `fold(max)` covers either.
        let track_length = core.track_length();
        let shape_reach = labels
            .iter()
            .filter_map(|l| {
                let shape = l.shape.as_ref()?;
                let binding = shape.s.as_ref()?;
                let (lo, hi, n) = match binding.x {
                    ShapeVar::T => {
                        let range = shape.t.as_ref()?.range; // T8 pairing ⇒ Some for every T binding
                        (range[0], range[1], SHAPE_DOMAIN_SAMPLES)
                    }
                    ShapeVar::Position => (0.0, track_length, SHAPE_POSITION_SAMPLES),
                };
                let (min, max) = span_over(&binding.program, lo, hi, n)?; // Some — T8 validated finite
                Some((min - l.s).abs().max((max - l.s).abs()))
            })
            .fold(0.0_f32, f32::max);
        let max_s_displacement = spring_reach.max(shape_reach);
        // lib-world-objects — the placed labels' glyph rows, laid out ONCE at the SAME canonical
        // mpp (the road-label convention documented above): the record's per-frame `height` scales
        // the row, so 0 is just "hidden" and never a division. Order = track order (Decision 7).
        let placed: Vec<PlacedCard> = validated
            .placed
            .iter()
            .map(|label| PlacedCard {
                quads: layout(&label.text, &font.glyphs, font.base, 1.0 / font.line_height),
                color: label.color,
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
            max_s_displacement,
        })
    }

    /// The body of `Engine::text_draw_ranges`, whose doc states the contract.
    pub(crate) fn draw_ranges(&self) -> Vec<f32> {
        self.ranges.clone()
    }

    /// This layer's slice length in the frame's value block (lib-world-objects, Decision 7): 6 per
    /// placed label (`x, y, z, yaw, height, alpha`).
    pub(crate) fn value_len(&self) -> usize {
        self.data.placed.len() * 6
    }

    /// Validate this layer's slice of a would-be value block (lib-world-objects, Decision 8 —
    /// decisions 36 + 60): every value finite; a placed `height` below 0 rejected; an `alpha`
    /// outside 0..=1 rejected. A `height` of 0 is LEGAL (it hides the sign). Returns the first bad
    /// value's index in the BLOCK (`base` + the offset into this slice). Pure — the entry validates
    /// BEFORE it copies (all-or-nothing).
    pub(crate) fn check_values(&self, values: &[f32], base: usize) -> Result<(), usize> {
        debug_assert_eq!(values.len(), self.value_len());
        for (i, record) in values.chunks_exact(6).enumerate() {
            let [x, y, z, yaw, height, alpha] = *record else {
                unreachable!("a placed label record is exactly 6 f32 (Decision 7's stride)");
            };
            let _ = (x, y, z, yaw);
            if !record[..4].iter().all(|v| v.is_finite()) {
                return Err(base + i * 6);
            }
            if !height.is_finite() || height < 0.0 {
                return Err(base + i * 6 + 4);
            }
            if !alpha.is_finite() || !(0.0..=1.0).contains(&alpha) {
                return Err(base + i * 6 + 5);
            }
        }
        Ok(())
    }

    /// Emit this frame's glyph billboards (engine-text.v1) — TWO label kinds into ONE back-to-front
    /// order (lib-world-objects, Decision 4). **Road-frame labels** (byte-identical): culled to the
    /// `s` window, resolved (§8 distance springs), placed on the road frame `R = N(s)`. **Placed
    /// labels** (Decision 2): a LINEAR pass over `data.placed` — camera depth only, no `s` window and
    /// no "past" cull (a placed label has no `s`; Q30 (a) — a sign past the track's end still draws)
    /// — its glyph row runs along its OWN right vector (the record's CLOCKWISE yaw, decision 34), and
    /// its `alpha` rides the per-label ranges tuple (road labels pass 1.0 — the blend is unchanged).
    /// Layout ran at construction (`new`); here we resolve, place, project, emit. A label whose `cz`
    /// leaves `[NEAR_PLANE, CULL_MAX_CZ]` is dropped (object-far-cull.md; the scenery twin).
    pub(crate) fn emit(
        &self,
        core: &Core,
        values: &[f32],
        buf: &mut Vec<f32>,
        ranges: &mut Vec<f32>,
    ) {
        let text = &self.data;
        let cam = core.camera_at(&core.sample(core.position));

        // ── The road-frame part ── (engine-text.v1, byte-identical): culled by the `s` window —
        // it draws nothing when the player is past the track's end.
        let mut order = self.road_order(core, &cam);

        // ── The placed part ── (lib-world-objects, Decision 2). `check_values` has bounded every
        // value already (finite; `height` ≥ 0 — a 0 hides the sign; `alpha` in 0..=1), so the pass
        // reads them as found; `set_value_block` validated all-or-nothing before any of them landed.
        for (index, card) in text.placed.iter().enumerate() {
            let record = &values[index * 6..index * 6 + 6];
            let [x, y, z, yaw_deg, height, alpha] = *record else {
                unreachable!("a placed label record is exactly 6 f32 (Decision 7's stride)");
            };
            if height == 0.0 {
                continue; // decision 36: a height of 0 is legal and hides the sign
            }
            let base = Vec3 { x, y, z };
            let cz = cam.depth(base);
            // The road path's camera-depth filter's twin (object-far-cull.md): NEAR_PLANE guards
            // the ÷scale blow-up, CULL_MAX_CZ the far side. Sound but incomplete — `emit_label`'s
            // per-glyph-corner check stays authoritative.
            if !(NEAR_PLANE..=CULL_MAX_CZ).contains(&cz) {
                continue;
            }
            // The glyph row's own right vector: right = (cos yaw, 0, −sin yaw) — N(s)'s twin at the
            // record's CLOCKWISE world yaw (decision 34), no facing flip (backface culling is off).
            let yaw = yaw_deg.to_radians();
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
    /// merge): the `s` window's in-view slice, resolved and camera-cull-filtered. EMPTY when the
    /// player is past the track's end or nothing is in the window — the placed part still runs
    /// (Q30 (a)). One small per-frame Vec over the in-view labels.
    fn road_order<'a>(&'a self, core: &Core, cam: &Camera) -> Vec<TextOrderEntry<'a>> {
        let text = &self.data;
        let Some((w_lo, w_hi, _, _)) = core.visible_window() else {
            return Vec::new(); // no road window (player past the track end) ⇒ no road label visible
        };
        // §8 — the anchor-keyed window widens by the max `s`-displacement so a label whose `s` spring moved it
        // into view (authored `s` outside, rendered inside) isn't culled ("fixed anchor, render moves"); 0 for
        // no `s`-animation ⇒ byte-identical cull.
        let margin = self.max_s_displacement;

        // Cull to the visible window — `text.labels` is s-sorted at construction (`validate_text`, the
        // scenery precedent), so this is a binary-search slice instead of a linear scan over every
        // declared label. Same strict bounds + widening as the old per-label `continue` check.
        let lo = text.labels.partition_point(|l| l.s <= w_lo - margin);
        let hi = text.labels.partition_point(|l| l.s < w_hi + margin);

        // The pass blends with depthMask off, so a later draw composites over an earlier ⇒ emit farthest
        // first. (cz, label, base, R = N(s), height_scale) — one small per-frame Vec over the in-view labels.
        let mut order: Vec<TextOrderEntry> = Vec::new();
        for label in &text.labels[lo..hi] {
            // resolve the shared `t` track ONCE per label — a parametric pair (two shaped props on one `t`)
            // reads the SAME value, so it traces a point (x(t), y(t)); None for a label with no `t` track.
            let shape_t = self.resolve_text_shape_t(core, label);
            // T4: `height_scale` is now a DIRECT multiplier (§ construction-time doc, `new`) — the
            // quads are baked at a fixed canonical unit, not at `label.height_m`, so this is just the
            // §8 animated-heightM resolve, no division. O5's `scale` precedent, mirrored: gate on the
            // RESOLVED value (not the declared `label.height_m`, which would freeze a pop-in label
            // hidden forever the instant `animate.heightM` exists — `resolve_text_prop`'s spring arm
            // never reads `konst` again once a spring is present), checked first so a permanently- or
            // currently-invisible label skips the rest of its per-label work too.
            let height_scale =
                self.resolve_text_prop(core, label, TextPropKind::HeightM, label.height_m, shape_t);
            if height_scale == 0.0 {
                continue;
            }
            // Resolve the §8 animated props (distance springs). Authored `s` is the driver ANCHOR; the RENDERED
            // `s` (spring value) is where the base is sampled. lateral / elevationM shift the base.
            let s_rendered = self.resolve_text_prop(core, label, TextPropKind::S, label.s, shape_t);
            // Near/"past" cull (object-far-cull.md amendment) — the scenery near-cull's twin, expressed
            // as a `continue` (this loop isn't an iterator chain). Checked before the far-cull `cz` block
            // below so a dropped label skips the rest of its per-label work too. Reads the RENDERED s,
            // never the authored anchor `label.s` — a spring/shape swinging the drawn position back
            // behind the player is caught even when its anchor is still ahead.
            if s_rendered < core.position - CULL_PAST_MARGIN_M {
                continue;
            }
            let lateral =
                self.resolve_text_prop(core, label, TextPropKind::Lateral, label.lateral, shape_t);
            let elevation = self.resolve_text_prop(
                core,
                label,
                TextPropKind::ElevationM,
                label.elevation_m,
                shape_t,
            );
            let lp = core.sample(s_rendered);
            let base = Vec3 {
                x: lp.center.x + lp.right_x() * lateral,
                y: lp.center.y + elevation,
                z: lp.center.z + lp.right_z() * lateral,
            };
            // Camera-relative far cull (object-far-cull.md) AND near-clip cull — the scenery
            // `.filter(cz >= NEAR_PLANE && cz <= CULL_MAX_CZ)` twin, just expressed as a `continue` since
            // this loop isn't an iterator chain. The near half guards against `scale = CAMERA_DEPTH / cz`
            // blowing up as cz→0⁺ (a glyph corner splaying into a screen-spanning wedge instead of
            // vanishing) — the vertex shader has no such guard for text (text stayed CPU-projected in the
            // scenery-only project-in-shader cut); a label has no window guarantee once `s`/shape
            // animation can carry it arbitrarily close to the camera. Computed before the near-cull-
            // equivalent `r`/push so a dropped label skips the rest of its work too.
            let cz = cam.depth(base);
            if !(NEAR_PLANE..=CULL_MAX_CZ).contains(&cz) {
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
                height_scale,
            });
        }
        order
    }

    /// The shared parameter-track value `t` for a shaped label's `x:"t"` bindings, or `None` if it has no
    /// `t` track (§8 — the scenery `resolve_shape_t` twin, DISTANCE-ONLY: `raw = (position − anchor_s −
    /// at)/over`, parked at `t0` before the trigger, then one-shot `min(raw,1)` (holds `t1`) or `looped`
    /// `rem_euclid` wrap). Memoized ONCE per label per frame so a parametric pair reads the SAME value. `&self`.
    fn resolve_text_shape_t(&self, core: &Core, label: &LaidLabel) -> Option<f32> {
        let param = label.shape.as_ref()?.t.as_ref()?;
        let raw = (core.position - label.s - param.at) / param.over; // distance-only (T8)
        let u = if raw <= 0.0 {
            0.0 // before the trigger ⇒ parked at t0
        } else if param.looped {
            // a wrap past f32 resolution births NaN from rem_euclid; saturate to t1 (never a garbled quad, §7).
            let wrapped = raw.rem_euclid(1.0);
            if wrapped.is_finite() { wrapped } else { 1.0 }
        } else {
            raw.min(1.0) // one-shot: holds t1 after one sweep
        };
        Some(param.range[0] + u * (param.range[1] - param.range[0]))
    }

    /// The resolved value of one text-label property at `core.position`, or its constant `konst` when the
    /// property is neither shaped nor sprung (§8 — the scenery `resolve_prop` twin, distance-only). Shape is
    /// OUTERMOST: a shaped positional prop is DERIVED `y = f(variable)`; single-channel (T8) bars a spring on
    /// it, so the shape return never skips a live spring. `shape_t` is the label's memoized track value.
    /// No trigger store / `core.time` / oscillation (text is distance-only). `&self` (pure — scrub-exact, 6.2).
    fn resolve_text_prop(
        &self,
        core: &Core,
        label: &LaidLabel,
        kind: TextPropKind,
        konst: f32,
        shape_t: Option<f32>,
    ) -> f32 {
        if let Some(binding) = label.shape.as_ref().and_then(|shape| shape.get(kind)) {
            let v = match binding.x {
                // T8 pairs every x:"t" binding with a t spec ⇒ shape_t is Some; konst is the never-hit backstop.
                ShapeVar::T => match shape_t {
                    Some(t) => t,
                    None => return konst,
                },
                ShapeVar::Position => core.position,
            };
            let y = eval_expr(&binding.program, v);
            debug_assert!(
                y.is_finite(),
                "text shape f(v) went non-finite between domain samples"
            );
            return y;
        }
        match label.animate.as_ref().and_then(|a| a.get(kind).as_ref()) {
            Some(spring) => eval_chain(spring, core.position - label.s),
            None => konst,
        }
    }
}

/// One label's per-frame sort-order entry (`TextLayer::emit`'s `order`, lib-world-objects Phase 3).
/// Road-frame labels carry the laid-out label + the resolved base/right/height; placed labels carry
/// the laid-out card + the record's base/right/height/alpha. Both kinds emit through the ONE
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
            ..
        } => (&card.quads, card.color, base, right, *height_scale, *alpha),
    };
    const U: Vec3 = Vec3 {
        x: 0.0,
        y: 1.0,
        z: 0.0,
    }; // world up — the glyph row stands vertical
    let start = (buf.len() / TEXT_FLOATS_PER_VERTEX) as f32;
    for q in quads {
        // A local glyph corner (dx along R, dy along U, both metres at the AUTHORED heightM) → world. An
        // animated heightM scales the row UNIFORMLY — applied to `dx`/`dy` FIRST so `height_scale == 1.0`
        // (the un-animated case) leaves the expression byte-for-byte identical (`dx * 1.0 == dx`), keeping the
        // byte-identical-when-absent baseline (6.1) exact — not merely ≈.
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
