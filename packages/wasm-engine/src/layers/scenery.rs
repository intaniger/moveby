//! `struct SceneryLayer` and its whole `impl`: the roadside billboards — their config, the one piece of
//! runtime animation state (the time-trigger slots), the per-frame emit with the two value resolvers, and
//! the reused vertex store. A track with no scenery has no scenery layer. It reads the core and no other
//! layer (lib-core-and-layers).

use crate::camera::Camera;
use crate::base::consts::{
    CULL_MAX_CZ, CULL_PAST_MARGIN_M, NEAR_PLANE, SCENERY_FLOATS_PER_VERTEX, VERTS_PER_QUAD_INDEXED,
};
use crate::anim::schema::{
    Driver, PropKind, ShapeVar, SHAPE_DOMAIN_SAMPLES, SHAPE_POSITION_SAMPLES,
};
use crate::layers::scenery::schema::{SceneryConfig, SceneryError, SceneryObject, validate_scenery};
use crate::core::Core;
use crate::base::expr::{eval_expr, span_over};
use crate::base::atlas::grid_cell_uv;
use crate::macros::push_quad4;
use crate::anim::spring::{chain_boundaries, eval_chain, eval_oscillation, s_reach};
use crate::route::track::TrackPoint;
use crate::base::vec::Vec3;
pub(crate) mod schema;
pub(crate) mod wire;

pub struct SceneryLayer {
    /// The validated, s-sorted scenery objects with their sprites and atlas grid (engine-scenery-objects.v1).
    /// `pub`: not a JS type; Rust-public so `tests/` can assert the result.
    pub config: SceneryConfig,
    /// Reused per-frame SCENERY vertex scratch for the zero-copy billboard upload (`fill_scenery_and_view`),
    /// sized once by `new` to `max_floats`, so it never reallocates ⇒ the `Float32Array::view` keeps a
    /// stable backing pointer (the field layer's `vbuf` twin). `pub`: not a JS type; Rust-public so `tests/`
    /// can assert against it.
    pub vbuf: Vec<f32>,
    /// `N_objects · VERTS_PER_QUAD_INDEXED · SCENERY_FLOATS_PER_VERTEX` — the scenery's per-frame worst case,
    /// computed once by `new`. Sizes `vbuf` AND the GL scenery store (`max_scenery_draw_bytes`).
    pub(crate) max_floats: usize,
    /// Per-object arm-slots for `time`-driven springs (scenery-object-animation.v1.3 Design §7b) — the ONE
    /// runtime animation state. Index-parallel to `config.objects`, sized ONCE by `new`
    /// (no per-frame alloc), all `None` until `arm` sets a slot; `reconcile` follows a seek.
    /// `pub`: not a JS type; Rust-public so `tests/` can assert the arm state.
    pub triggers: Vec<PropTriggers>,
    /// v1.4 — the max |rendered_s − anchor_s| over `s`-animated objects, computed once in `new`. The
    /// scenery cull widens its anchor-keyed binary-search window by this so an object whose `s` spring moves
    /// it INTO view (anchor outside, rendered inside) isn't wrongly culled ("fixed anchor, render moves",
    /// §6.12). 0 when no `s` animation ⇒ no widening (byte-identical cull).
    max_s_displacement: f32,
    /// emit-hotpath-bounds §② — direct-address table `sprite id → palette index` (into `config.sprites`),
    /// built ONCE by `new` so the per-frame billboard emit joins each object to its sprite in O(1)
    /// instead of an O(P) linear scan. Sized to the atlas grid (`cols·rows`); `u32::MAX` marks an empty cell.
    /// Private layer state.
    sprite_index: Vec<u32>,
}

/// The per-object `time`-driver arm-slots — one `Option<f32>` per animatable property (`None` = unarmed,
/// `Some(τ)` = armed when the core's `time` was `τ`; Design §7b). Mirrors `SceneryAnimation`'s
/// fields so `get`/`set`
/// stay a by-kind `match` (OQ4); `Default` (all `None`) is a distance-only / un-animated object's resting
/// state — one scalar per armed property, NOT an `(x, v)` integrator. `pub` fields: the `tests/` idiom.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct PropTriggers {
    pub rotation_deg: Option<f32>,
    pub pitch_deg: Option<f32>,
    pub roll_deg: Option<f32>,
    pub scale: Option<f32>,
    pub lateral: Option<f32>,
    pub elevation_m: Option<f32>,
    pub s: Option<f32>,
    /// v1.6 shape — the shared `t` track's arm slot (a TIME-driven `t` only; the ONE slot the RFC's
    /// Design §5 adds, the v1.3 pattern verbatim). NOT a `PropKind`: the track is per-OBJECT (shared by
    /// its bindings), not per-prop, so it sits beside the by-kind seven with its own arm/reconcile guard.
    pub shape_t: Option<f32>,
}

impl PropTriggers {
    /// This property's arm time (`None` = unarmed). The by-kind read (OQ4), mirroring `SceneryAnimation::get`.
    fn get(&self, kind: PropKind) -> Option<f32> {
        match kind {
            PropKind::RotationDeg => self.rotation_deg,
            PropKind::PitchDeg => self.pitch_deg,
            PropKind::RollDeg => self.roll_deg,
            PropKind::Scale => self.scale,
            PropKind::Lateral => self.lateral,
            PropKind::ElevationM => self.elevation_m,
            PropKind::S => self.s,
        }
    }
    /// Arm (`Some(τ)`) or un-arm (`None`) this property's slot.
    fn set(&mut self, kind: PropKind, value: Option<f32>) {
        match kind {
            PropKind::RotationDeg => self.rotation_deg = value,
            PropKind::PitchDeg => self.pitch_deg = value,
            PropKind::RollDeg => self.roll_deg = value,
            PropKind::Scale => self.scale = value,
            PropKind::Lateral => self.lateral = value,
            PropKind::ElevationM => self.elevation_m = value,
            PropKind::S => self.s = value,
        }
    }
}

/// One scenery card's per-frame sort-order entry (`SceneryLayer::emit`'s `order`). Road-frame cards
/// carry what the build pass re-derives — the object, its resolved `TrackPoint`, its shared `t` and
/// its resolved `lateral` (carried forward so the build pass never re-resolves what the sort pass
/// computed; both are pure, so a second call would be redundant). Placed cards carry their RESOLVED
/// pose — every value arrived in the block, so there is no per-card resolve step (lib-world-objects
/// Decision 1).
enum SceneryOrderEntry<'a> {
    /// (cz, absolute index, object, resolved sample, shared `t`, resolved lateral)
    Road(f32, usize, &'a SceneryObject, TrackPoint, Option<f32>, f32),
    /// A placed card: cz + the resolved pose + the foot point from the record.
    Placed {
        cz: f32,
        pose: CardPose,
        foot: Vec3,
    },
}

impl SceneryOrderEntry<'_> {
    /// The back-to-front sort key: `cz = (foot − eye)·forward` — the buffer's OWN depth metric
    /// (`forward.y = 0` ⇒ height-independent), not Euclidean distance, which disagrees at large
    /// lateral offset on a bend (contract guar. 6).
    fn cz(&self) -> f32 {
        match self {
            SceneryOrderEntry::Road(cz, ..) => *cz,
            SceneryOrderEntry::Placed { cz, .. } => *cz,
        }
    }
}

impl SceneryLayer {
    /// Validate (O1–O11) and s-sort the config against the route, then size every per-object store — the
    /// SINGLE site for the `config` ↔ `max_floats` ↔ `vbuf` invariant (§1: state confined behind one seam),
    /// shared by `Engine::from_parts` (the JS path) and `demo_with_scenery` (the `tests/` path). The store
    /// is sized to the per-frame worst case `N_objects · VERTS_PER_QUAD_INDEXED · SCENERY_FLOATS_PER_VERTEX`
    /// (every declared object visible at once — quad-index-buffer Phase 5: scenery emits 4 unique
    /// corners/object via `push_quad4!`, not 6), so `vbuf` never reallocates ⇒ the
    /// `fill_scenery_and_view` `unsafe` view's backing pointer is stable (the field layer's `vbuf` twin).
    /// This is also OQ1's resolved capacity formula — the fail-loud Uint16 guard (Phase 6, JS) is what
    /// actually protects this count against the 16,383-quad index cap; this sizing is unaffected by it.
    pub(crate) fn new(core: &Core, config: SceneryConfig) -> Result<SceneryLayer, SceneryError> {
        let mut validated = validate_scenery(config, core.track_length())?;
        let max_floats =
            validated.objects.len() * VERTS_PER_QUAD_INDEXED * SCENERY_FLOATS_PER_VERTEX;
        // One arm-slot record per object (Design §7b) — sized ONCE here, index-parallel to the s-sorted
        // objects, all `None`; only `update`/`seek` mutate it. Distance-only objects never touch their slot.
        let triggers = vec![PropTriggers::default(); validated.objects.len()];
        // scenery-animation-keyframes — precompute each animated chain's per-boundary state ONCE (the pure fn
        // of the immutable spec; the `max_s_displacement`/`sprite_index` construction-time-derived-state grain,
        // NOT per-frame state — so emit stays `&self`). `eval_chain` then reads `boundaries` `&self` per frame.
        // The v1 two-state (`n = 1`) gets `boundaries[0] = (from, 0)` — no carry — so it stays byte-identical.
        for obj in validated.objects.iter_mut() {
            if let Some(anim) = &mut obj.animate {
                for kind in PropKind::ALL {
                    if let Some(spring) = anim.get_mut(kind) {
                        spring.boundaries = chain_boundaries(spring);
                    }
                }
            }
        }
        // v1.4 — the cull margin for `s`-animated objects: the max |rendered-s − anchor| so the anchor-keyed
        // emit window still catches an object whose rendered `s` moved it into view. Generalized to the keyframe
        // chain by SAMPLING `eval_chain` over the reachable driver range (`s_reach`) — a `reach + swing` analytic
        // pad is a v0 = 0 bound INVALID under carried momentum (`scenery-shape-equation`: "chain-sampled"). Read
        // AFTER the boundary fill above — `eval_chain` reads the precomputed `boundaries`. 0 ⇒ no `s`-animation.
        let spring_reach = validated
            .objects
            .iter()
            .filter_map(|o| Some(s_reach(o.animate.as_ref()?.s.as_ref()?, o.s)))
            .fold(0.0_f32, f32::max);
        // v1.6 — a SHAPED `s` also renders off its anchor: widen by `max |f(vᵢ) − s|` over the same
        // per-source grid O10 already validated finite (§4 — one sweep, two facts: `span_over` is the
        // sampler behind `finite_over`, re-run here for its extrema). The `t` span is exact (`u ∈ [0,1]`,
        // loop or one-shot — no overshoot); `position` spans the whole track. Single-channel (O10) means
        // no object carries BOTH an `s` spring and an `s` shape, but different objects may — the shared
        // `fold(max)` covers the fleet either way. 0 ⇒ no widening (byte-identical cull).
        // NOTE (fleet-global saturation, named honestly): the margin is ONE global f32, so a single
        // track-spanning shaped `s` (e.g. a position-sourced binding whose extrema reach track scale)
        // admits EVERY object into the per-frame order pass — the sort/project-cull then runs O(N_total),
        // not O(in-window). Same structural property as the v1.4 `s_reach` (a big spring widens the whole
        // fleet's window); correct-by-over-admission, profiler-gated: per-OBJECT margins are the future
        // fix if a real scene ever pays for it.
        let track_length = core.track_length();
        let shape_reach = validated
            .objects
            .iter()
            .filter_map(|o| {
                let shape = o.shape.as_ref()?;
                let binding = shape.s.as_ref()?;
                let (lo, hi, n) = match binding.x {
                    ShapeVar::T => {
                        let range = shape.t.as_ref()?.range; // O10 pairing ⇒ Some for every T binding
                        (range[0], range[1], SHAPE_DOMAIN_SAMPLES)
                    }
                    ShapeVar::Position => (0.0, track_length, SHAPE_POSITION_SAMPLES),
                };
                let (min, max) = span_over(&binding.program, lo, hi, n)?; // Some — O10 validated finite
                Some((min - o.s).abs().max((max - o.s).abs()))
            })
            .fold(0.0_f32, f32::max);
        let max_s_displacement = spring_reach.max(shape_reach);
        // ── emit-hotpath-bounds §② — the sprite-id → palette-index direct-address table (CLRS 11.1), built
        // ONCE so the per-frame emit's sprite join is O(1), not an O(P) `find()` scan. O2 bounds every id <
        // cols·rows and forbids duplicates ⇒ the table is exact; `u32::MAX` marks a grid cell with no sprite.
        // O1 caps the grid at `MAX_ATLAS_CELLS` (one u32 per cell), so this allocation is small by
        // validation, not by luck.
        let cell_count = validated.atlas.cell_count() as usize;
        let mut sprite_index = vec![u32::MAX; cell_count];
        for (i, sp) in validated.sprites.iter().enumerate() {
            sprite_index[sp.sprite as usize] = i as u32;
        }
        Ok(SceneryLayer {
            vbuf: Vec::with_capacity(max_floats),
            max_floats,
            triggers,
            max_s_displacement,
            sprite_index,
            config: validated,
        })
    }

    /// ARM every `time`-driven spring whose approach distance has reached its trigger (Design §7c). Called by
    /// `Engine::update` AFTER the position/time advance — a `&mut self` step the `&self` emit cannot do.
    /// Level-triggered (the CONDITION `d ≥ at` while unarmed, not the edge) ⇒ robust to frame pacing; the
    /// `is_none()` guard leaves an already-armed in-region prop alone (it keeps settling). A no-op with no
    /// time props. (Disjoint-field borrow: `scenery` borrows `self.config`, the slot writes
    /// `self.triggers` — different fields, with `position`/`time` copied out first.)
    pub(crate) fn arm(&mut self, core: &Core) {
        let scenery = &self.config;
        let (position, time) = (core.position, core.time);
        for (i, obj) in scenery.objects.iter().enumerate() {
            let d = position - obj.s;
            // v1.6 shape — the shared `t` track's arm: the SAME level-triggered rule as a per-prop
            // spring (time-driven ∧ unarmed ∧ d ≥ at ⇒ stamp the clock), on the track's own slot.
            // Checked BEFORE the `animate` guard below — a shape-only object has no `animate`.
            if let Some(param) = obj.shape.as_ref().and_then(|shape| shape.t.as_ref())
                && matches!(param.driver, Driver::Time)
                && self.triggers[i].shape_t.is_none()
                && d >= param.at
            {
                self.triggers[i].shape_t = Some(time);
            }
            let Some(anim) = &obj.animate else { continue };
            for kind in PropKind::ALL {
                let Some(spring) = anim.get(kind) else {
                    continue;
                };
                // time chains are single-keyframe (O8: n ≥ 2 ⇒ distance), so keyframes[0].at IS the arm threshold.
                if matches!(spring.driver, Driver::Time)
                    && self.triggers[i].get(kind).is_none()
                    && d >= spring.keyframes[0].at
                {
                    self.triggers[i].set(kind, Some(time));
                }
            }
        }
    }

    /// RECONCILE the trigger store after a `seek` jumped `position` without advancing `time` (Design §7d):
    /// `d < at` ⇒ un-arm (seeking back before the trigger rewinds it); `d ≥ at` & unarmed ⇒ arm at the
    /// current `core.time` (crossed in via the seek); `d ≥ at` & already armed ⇒ KEEP `τ` (an in-region
    /// nudge must NOT re-stamp the clock and snap a settling spring back to `from`). Deterministic given the
    /// update/seek history — but a crossing `seek` RE-TRIGGERS rather than replays (the owned scrub cost).
    pub(crate) fn reconcile(&mut self, core: &Core) {
        let scenery = &self.config;
        let (position, time) = (core.position, core.time);
        for (i, obj) in scenery.objects.iter().enumerate() {
            let d = position - obj.s;
            // v1.6 shape — reconcile the shared `t` track's slot by the SAME three-way rule as a
            // per-prop spring (before the `animate` guard: a shape-only object has no `animate`).
            if let Some(param) = obj.shape.as_ref().and_then(|shape| shape.t.as_ref())
                && matches!(param.driver, Driver::Time)
            {
                let slot = self.triggers[i].shape_t;
                self.triggers[i].shape_t = if d < param.at {
                    None // seeked back before the trigger ⇒ rewind (re-triggers on re-approach)
                } else if slot.is_none() {
                    Some(time) // crossed in via the seek ⇒ arm at the current clock
                } else {
                    slot // in-region nudge ⇒ KEEP τ (never re-stamp a running sweep)
                };
            }
            let Some(anim) = &obj.animate else { continue };
            for kind in PropKind::ALL {
                let Some(spring) = anim.get(kind) else {
                    continue;
                };
                if !matches!(spring.driver, Driver::Time) {
                    continue;
                }
                let slot = self.triggers[i].get(kind);
                let reconciled = if d < spring.keyframes[0].at {
                    None
                } else if slot.is_none() {
                    Some(time)
                } else {
                    slot
                };
                self.triggers[i].set(kind, reconciled);
            }
        }
    }

    /// Emit this frame's textured billboards. TWO card kinds go into ONE back-to-front order:
    ///
    /// **Road-frame cards** (lib-core-and-layers, byte-identical) — read the validated, s-sorted
    /// `config.objects`, cull them to the visible window (a binary-search slice — the road/field
    /// idiom), build each card on the road frame (`base = C(s) + N(s)·lateral`, `base.y =
    /// sample(s).center.y + elevation`, size = `worldSize · scale`), with its horizontal axis YAWED
    /// about world-up by `rotationDeg` (α=0 ⇒ down-road facing, the byte-identical baseline).
    ///
    /// **Placed cards** (lib-world-objects, Decision 1) — a LINEAR pass over `config.placed` (the
    /// tracks are small: `track.bin` holds 193, Decision 5), camera depth only. No `s` window and no
    /// "past" cull: a placed object has no `s`, so this pass runs even when the road part found no
    /// window (Q30 (a): a sign past the track's end still draws). Its size is the asset's per-frame
    /// `width`/`height` times the record's `scale`; its basis is `Basis::WORLD` and its yaw arrives
    /// CLOCKWISE (decision 34), negated once for the rotation code's sign (ST1).
    ///
    /// Both kinds emit the 4 WORLD-SPACE corners — the vertex shader does the `dot(q, forward)`
    /// projection (project-in-shader; `Camera::project`'s exact math, mirrored line-for-line in
    /// scenery.vert.glsl), carrying RAW (unscaled) u/v that the shader multiplies by its own `scale`
    /// (the fragment divides back, the ÷scale idiom).
    ///
    /// Cards draw BACK-TO-FRONT (far→near) so the alpha blend (depthMask off) composites correctly.
    /// The sort key is `cz = (foot − eye)·forward` — the buffer's OWN depth metric (`forward.y = 0` ⇒
    /// height-independent), NOT Euclidean distance, which disagrees at large lateral offset on a bend
    /// (contract guar. 6). `total_cmp` + a STABLE sort ⇒ equal-depth cards keep INSERTION order —
    /// road entries enter first (in `s` order), placed entries second (in track order) ⇒ ties are
    /// deterministic (§11). A card whose `cz` exceeds `CULL_MAX_CZ` is dropped (object-far-cull.md) —
    /// the `s`-window above is only an arc-length PROXY for camera distance; this is the actual
    /// camera-relative bound, using the SAME `cz` already computed for the sort key. A road card whose
    /// RENDERED `s` has fallen more than `CULL_PAST_MARGIN_M` behind the player is also dropped
    /// (object-far-cull.md near/"past" cull amendment) — a road-position guard `cz` can't express,
    /// since a behind-in-`s` card can still have `cz > 0` on a bend. The PLACED path has neither
    /// `s`-based cull (no `s` to test) — that difference is by design (Decision 5).
    pub(crate) fn emit(&self, core: &Core, values: &[f32], buf: &mut Vec<f32>) {
        let scenery = &self.config;
        let cam = core.camera_at(&core.sample(core.position));

        // ── The road-frame part ── (lib-core-and-layers, byte-identical).
        let mut order = self.road_order(core, &cam);

        // ── The placed part ── (lib-world-objects, Decision 5). `check_values` has bounded every
        // value already (finite; sizes and `scale` ≥ 0 — a 0 hides the card), so the pass reads them
        // as found; `set_value_block` validated all-or-nothing before any of them landed.
        let assets = scenery.assets.len();
        for (index, placed) in scenery.placed.iter().enumerate() {
            let record = &values[assets * 2 + index * 7..assets * 2 + index * 7 + 7];
            let [x, y, z, yaw_deg, pitch_deg, roll_deg, scale] = *record else {
                unreachable!("a placed record is exactly 7 f32 (Decision 7's stride)");
            };
            if scale == 0.0 {
                continue; // O5's live-value gate: 0 = "hidden right now" (decision 36: legal)
            }
            let asset = &scenery.assets[placed.asset as usize]; // O13: the join is declared
            let width = values[2 * placed.asset as usize];
            let height = values[2 * placed.asset as usize + 1];
            if width == 0.0 || height == 0.0 {
                continue; // decision 36: a size of 0 is legal and hides the card
            }
            let foot = Vec3 { x, y, z };
            let cz = cam.depth(foot);
            // The road path's camera-depth filter's twin: NEAR_PLANE guards the shader's
            // `scale = CAMERA_DEPTH / cz` blow-up (cz→0⁺ ⇒ scale→∞), CULL_MAX_CZ the far side
            // (object-far-cull.md). Sound but incomplete — `emit_card`'s per-corner check stays
            // authoritative (a wide/rotated card's corner can dip inside NEAR_PLANE when its foot
            // clears it).
            if !(NEAR_PLANE..=CULL_MAX_CZ).contains(&cz) {
                continue;
            }
            // The ½-texel-inset UV rect of the asset's block — the sprite join's UV twin
            // (`grid_cell_uv`; v = 0 is the atlas TOP, unflipped upload).
            let uv = grid_cell_uv(asset.cell, asset.cell_span, &scenery.atlas);
            order.push(SceneryOrderEntry::Placed {
                cz,
                pose: CardPose {
                    // Decision 34: the record's yaw is CLOCKWISE world yaw (+90° faces +X); the
                    // rotation code's ψ is today's counter-clockwise sign — negate once (ST1).
                    yaw_deg: -yaw_deg,
                    pitch_deg,
                    roll_deg,
                    half_width: width * scale * 0.5,
                    height: height * scale,
                    origin: placed.rotation_origin,
                    uv,
                },
                foot,
            });
        }

        // Back-to-front order (contract guar. 6, the doc above): farthest card emitted first.
        order.sort_by(|a, b| b.cz().total_cmp(&a.cz()));

        for entry in &order {
            match entry {
                // A placed card: every value arrived in the block, so there is no per-card resolve —
                // the pose was resolved during the admission pass above (Decision 1).
                SceneryOrderEntry::Placed { pose, foot, .. } => {
                    emit_card(buf, &cam, &Basis::WORLD, *foot, pose);
                }
                // A road-frame card: resolve the animatable properties at the current (position,
                // time, trigger store) — the constant path when un-animated (guar. 12).
                SceneryOrderEntry::Road(..) => {
                    self.emit_road_card(buf, &cam, core, entry);
                }
            }
        }
    }

    /// The road-frame cards' unsorted order entries (lib-core-and-layers, moved verbatim by Phase 2's
    /// merge): the `s` window's in-view slice, resolved and camera-cull-filtered. EMPTY when the
    /// player is past the track's end or nothing is in the window — the placed part still runs (Q30
    /// (a)). One small per-frame Vec over the in-view slice (bounded by N_objects, small), grown from
    /// empty — NOT the zero-copy `vbuf` (that stays alloc-free). It is a known remaining per-frame
    /// allocation, the same shape the field emit had before emit-hotpath-bounds §③ removed its `ids`
    /// Vec; removing this one the same way is a perf change that waits for a profile (the 2026-11-29
    /// review left it, note N1).
    fn road_order<'a>(&'a self, core: &Core, cam: &Camera) -> Vec<SceneryOrderEntry<'a>> {
        let scenery = &self.config;
        let Some((w_lo, w_hi, _, _)) = core.visible_window() else {
            return Vec::new(); // player past the track end → nothing visible
        };

        // Cull to the visible window — the s-sorted objects make this a binary-search slice (the road /
        // field walk). Strict bounds: a card exactly at an edge would project off-screen / unstably.
        // Widen the anchor-keyed window by the max `s`-animation displacement so an object whose rendered `s`
        // moved it INTO view (anchor outside, rendered inside) is still emitted (§6.12). 0 ⇒ no widening
        // (byte-identical to v1.3). The extra objects this admits get culled in the build below — behind
        // the camera via `Camera::project`'s CULL_MIN_CZ, or beyond it via CULL_MAX_CZ (object-far-cull.md).
        let margin = self.max_s_displacement;
        let lo = scenery.objects.partition_point(|o| o.s <= w_lo - margin);
        let hi = scenery.objects.partition_point(|o| o.s < w_hi + margin);
        if lo >= hi {
            return Vec::new(); // nothing in this frame's window
        }

        // Back-to-front order (contract guar. 6). Each entry carries its
        // TrackPoint AND its
        // resolved `lateral` (the shape_t/lp precedent, extended — `resolve_prop` is pure and deterministic
        // at a fixed (position, time, triggers), so re-calling it in the build loop below would recompute
        // the IDENTICAL value; carrying it here removes that redundant per-object call) so the card build
        // below need not re-derive either. cz is height-independent, so base.y here is immaterial to
        // the key; it is the true foot point for clarity.
        scenery.objects[lo..hi]
            .iter()
            .enumerate()
            .filter_map(|(wi, obj)| {
                let index = lo + wi; // absolute index — `config.objects` ↔ `triggers` (Design §4/§7)
                // v1.6 — the shared `t` track is resolved ONCE per object per frame and carried in the
                // order tuple (the lp precedent), so every binding — sort pass AND build pass — reads
                // the SAME parametric value (guarantee 13).
                let shape_t = self.resolve_shape_t(core, obj, index);
                // The RENDERED position: `s`-animation springs it from the authored anchor `obj.s`. The
                // driver reads the ANCHOR (resolve_prop ⇒ d = position − obj.s), so `s` never self-references;
                // `sample` clamps an off-track rendered s. Cull/sort/build all use this lp (v1.4, §6.12).
                let rendered_s = self.resolve_prop(core, obj, index, PropKind::S, obj.s, shape_t);
                // Near/"past" cull (object-far-cull.md amendment): drop an object whose RENDERED `s` has
                // fallen more than CULL_PAST_MARGIN_M behind the player — "you have driven past it". Reads
                // rendered_s, never the authored anchor `obj.s`, so a spring/shape swinging the drawn
                // position back behind the player is caught even when its anchor is still ahead. `cz`
                // alone can't express "past" (a behind-in-`s` object can have cz > 0 on a bend), so this
                // is a road-position check, independent of the cz far-cull below.
                if rendered_s < core.position - CULL_PAST_MARGIN_M {
                    return None;
                }
                let lp = core.sample(rendered_s);
                // Animated `lateral` is resolved next: it (and only it) perturbs the cz sort key — forward.y
                // = 0 makes elevation cz-immaterial, and rotation/scale move only corner offsets (Design §4).
                // Carried forward in the tuple below so the build loop doesn't re-resolve it (see above).
                let lateral =
                    self.resolve_prop(core, obj, index, PropKind::Lateral, obj.lateral, shape_t);
                let base = Vec3 {
                    x: lp.center.x + lp.right_x() * lateral,
                    y: lp.center.y + obj.elevation_m, // cz-immaterial (forward.y = 0); the constant foot point
                    z: lp.center.z + lp.right_z() * lateral,
                };
                Some((cam.depth(base), index, obj, lp, shape_t, lateral))
            })
            // Camera-relative far cull (object-far-cull.md) AND near-clip cull: a card whose foot sits
            // closer than NEAR_PLANE has `scale = CAMERA_DEPTH / cz` blow up (cz→0⁺ ⇒ scale→∞) in the
            // vertex shader — NOT caught by its `step(1e-4, cz)` safety net (1e-4, tuned for the pure
            // behind-camera case, far too permissive for this). A sound but INCOMPLETE pre-filter: see
            // the authoritative per-corner check below (a wide/rotated card's corner can dip inside
            // NEAR_PLANE even when its foot clears it — this catches the common case cheaply).
            .filter(|entry| entry.0 >= NEAR_PLANE && entry.0 <= CULL_MAX_CZ)
            .map(|(cz, index, obj, lp, shape_t, lateral)| {
                SceneryOrderEntry::Road(cz, index, obj, lp, shape_t, lateral)
            })
            .collect()
    }

    /// Build ONE road-frame card (lib-core-and-layers, moved verbatim by Phase 2's merge): resolve its
    /// animatable properties, join it to its sprite, and hand the shared tail (`emit_card`) the road
    /// basis. The `lateral` arrives pre-resolved (carried in the order entry — `resolve_prop` is pure,
    /// so the sort pass's value is the identical one).
    fn emit_road_card(
        &self,
        buf: &mut Vec<f32>,
        cam: &Camera,
        core: &Core,
        entry: &SceneryOrderEntry<'_>,
    ) {
        let SceneryOrderEntry::Road(_, index, obj, lp, shape_t, lateral) = entry else {
            unreachable!("emit_road_card takes a Road entry");
        };
        let scenery = &self.config;
        let rotation_deg =
            self.resolve_prop(core, obj, *index, PropKind::RotationDeg, obj.rotation_deg, *shape_t);
        // O5: gate on the RESOLVED scale (Tiger's call) — the live, per-frame value, not
        // `obj.scale` frozen at authoring time. `obj.scale == 0` is legitimate "starts hidden," but
        // if `animate.scale` is also declared (a pop-in), the object must stop being skipped the
        // moment the spring carries it away from 0 — checking the declared field would keep it
        // hidden FOREVER, since `resolve_prop`'s spring arm never even reads `obj.scale` again once
        // a spring exists. Gating here, after resolve_prop, reflects "is it visible RIGHT NOW", the
        // only question that matters while the player is actually driving past it.
        let scale = self.resolve_prop(core, obj, *index, PropKind::Scale, obj.scale, *shape_t);
        if scale == 0.0 {
            return;
        }
        let elevation_m =
            self.resolve_prop(core, obj, *index, PropKind::ElevationM, obj.elevation_m, *shape_t);
        let pitch_deg =
            self.resolve_prop(core, obj, *index, PropKind::PitchDeg, obj.pitch_deg, *shape_t);
        let roll_deg =
            self.resolve_prop(core, obj, *index, PropKind::RollDeg, obj.roll_deg, *shape_t);
        // Join to the object's sprite (its world size + UV cell) via the §② direct-address table —
        // O(1), replacing the old O(P) `sprites.iter().find()`. O3 (validate_scenery) guarantees the
        // sprite is declared, so this never misses; the two `else return` are the fail-loud-not-panic
        // backstop (§3 — no panic in the per-frame hot path), never hit: an out-of-grid id, or an
        // empty-cell SENTINEL (`u32::MAX`) indexing past `sprites`, both fall through to `return`.
        let Some(&pi) = self.sprite_index.get(obj.sprite as usize) else {
            return;
        };
        let Some(sprite) = scenery.sprites.get(pi as usize) else {
            return;
        };
        // The ½-texel-inset UV rect of the sprite's grid cell: [u0, v0, u1, v1] = left, top, right,
        // bottom (v = 0 is the atlas TOP — unflipped upload, §4). ST2's `grid_cell_uv`.
        let [u0, v0, u1, v1] = grid_cell_uv(obj.sprite, sprite.cell_span, &scenery.atlas);

        // Scaled world extents: half the width along the card's horizontal axis, full height along world up.
        let half_w = sprite.world_size[0] * scale * 0.5;
        let height = sprite.world_size[1] * scale;
        let base_y = lp.center.y + elevation_m; // ride the graded surface (+ optional lift)

        let foot = Vec3 {
            x: lp.center.x + lp.right_x() * lateral, // base foot-center (the v1.4 pivot)
            y: base_y,
            z: lp.center.z + lp.right_z() * lateral,
        };
        emit_card(
            buf,
            cam,
            &Basis::road(lp),
            foot,
            &CardPose {
                yaw_deg: rotation_deg,
                pitch_deg,
                roll_deg,
                half_width: half_w,
                height,
                origin: obj.rotation_origin, // [0,1]×[0,1], validated (O11)
                uv: [u0, v0, u1, v1],
            },
        );
    }

    /// This layer's slice length in the frame's value block (lib-world-objects, Decision 7): 2 per
    /// asset (`width`, `height`), then 7 per placed object (`x, y, z, yaw, pitch, roll, scale`).
    pub(crate) fn value_len(&self) -> usize {
        self.config.assets.len() * 2 + self.config.placed.len() * 7
    }

    /// Validate this layer's slice of a would-be value block (lib-world-objects, Decision 8 —
    /// decisions 36 + 60): every value finite; an asset size below 0 rejected; a placed `scale`
    /// below 0 rejected. A size of 0 and a `scale` of 0 are LEGAL (they hide the card). Returns the
    /// first bad value's index in the BLOCK (`base` + the offset into this slice), so the library can
    /// map it to the function's name. Pure — the entry validates BEFORE it copies (all-or-nothing).
    pub(crate) fn check_values(&self, values: &[f32], base: usize) -> Result<(), usize> {
        debug_assert_eq!(values.len(), self.value_len());
        let asset_values = self.config.assets.len() * 2;
        for (i, size) in values[..asset_values].iter().enumerate() {
            if !size.is_finite() || *size < 0.0 {
                return Err(base + i);
            }
        }
        for (object, record) in values[asset_values..].chunks_exact(7).enumerate() {
            for (j, value) in record[..6].iter().enumerate() {
                if !value.is_finite() {
                    return Err(base + asset_values + object * 7 + j);
                }
            }
            let scale = record[6];
            if !scale.is_finite() || scale < 0.0 {
                return Err(base + asset_values + object * 7 + 6);
            }
        }
        Ok(())
    }

    /// The object's shared parameter value `t` for this frame, or `None` when it declares no `t` track —
    /// resolved ONCE per object per frame in the emit walk and THREADED to every `resolve_prop` call
    /// (guarantee 13: two+ bindings on one `t` read the SAME value — that shared value is what makes
    /// the pair a parametric point `(x(t), y(t))`). The sweep is LINEAR in the driver (Design §5):
    /// `raw = (drv − at)/over`; parked at `t0` before the trigger; then one-shot `min(raw, 1)` — holds
    /// `t1` — or `looped` `rem_euclid(1)` — wraps, `u ∈ [0, 1)`, seamless iff the curve is closed (OQ6).
    /// Distance (the default) reads the approach distance ⇒ pure in `position`, scrub-exact; time reads
    /// the v1.3 arm slot (`shape_t`, stamped by update/seek) — the 6.2 wall-clock carve-out. `&self` (pure).
    fn resolve_shape_t(&self, core: &Core, obj: &SceneryObject, index: usize) -> Option<f32> {
        let param = obj.shape.as_ref()?.t.as_ref()?;
        let raw = match param.driver {
            Driver::Distance => (core.position - obj.s - param.at) / param.over,
            Driver::Time => self.triggers[index]
                .shape_t
                .map_or(0.0, |armed_at| (core.time - armed_at) / param.over),
        };
        let u = if raw <= 0.0 {
            0.0 // before the trigger ⇒ parked at t0 (both modes)
        } else if param.looped {
            // LOOP: wraps forever — u ∈ [0, 1). `rem_euclid` births NaN from an INFINITE raw: O10
            // bounds the distance driver at construction, but the TIME driver's clock is unbounded,
            // so a wall-clock sweep can outgrow f32 under an O10-legal tiny `over`. Saturate to t1
            // (the one-shot arm's own saturation), never emit NaN (§7 — no silent garbled card).
            let wrapped = raw.rem_euclid(1.0);
            if wrapped.is_finite() { wrapped } else { 1.0 }
        } else {
            raw.min(1.0) // ONE-SHOT: holds t1 after one sweep (inf raw saturates here too)
        };
        Some(param.range[0] + u * (param.range[1] - param.range[0]))
    }

    /// The animated value of one scenery property at the current `(core.position, core.time, trigger store)`,
    /// or its constant `konst` when the property is not animated (engine-scenery-objects.v1.3 guar. 12). The
    /// closed-form `spring::eval` does the math; this just picks the driving variable: distance ⇒ approach
    /// distance `d = position − s`; time ⇒ `core.time − τ_trigger` (or `from` while unarmed). `&self` (pure).
    /// `shape_t` is the per-object memoized track value from `resolve_shape_t` (v1.6, guarantee 13).
    fn resolve_prop(
        &self,
        core: &Core,
        obj: &SceneryObject,
        index: usize,
        kind: PropKind,
        konst: f32,
        shape_t: Option<f32>,
    ) -> f32 {
        // v1.6 — the shape channel is the OUTERMOST rule (Design §5): a shaped positional prop is
        // DERIVED, y = f(variable). Single-channel (O10) bars animate/oscillate on a shaped prop, so
        // returning here never skips a live spring/LFO below.
        if let Some(binding) = obj.shape.as_ref().and_then(|shape| shape.get(kind)) {
            let v = match binding.x {
                // O10 pairs every x:"t" binding with a t spec ⇒ shape_t is Some here; the konst return
                // is the fail-soft never-hit backstop (§3: no panic on the per-frame hot path — the
                // sprite-index `else continue` precedent).
                ShapeVar::T => match shape_t {
                    Some(t) => t,
                    None => return konst,
                },
                ShapeVar::Position => core.position,
            };
            let y = eval_expr(&binding.program, v);
            // The OQ1 dev-build tripwire for the documented between-samples residual (a pole the O10
            // 257/1025-point sampler missed). Compiled out of the release .wasm — no shipped panic path.
            debug_assert!(
                y.is_finite(),
                "shape f(v) went non-finite between domain samples"
            );
            return y;
        }
        // base = the spring's value (or the authored constant) — engine-scenery-objects.v1.3.
        let base = match obj.animate.as_ref().and_then(|a| a.get(kind).as_ref()) {
            Some(spring) => match spring.driver {
                Driver::Distance => eval_chain(spring, core.position - obj.s),
                Driver::Time => self.triggers[index]
                    .get(kind)
                    .map_or(spring.from, |t0| eval_chain(spring, core.time - t0)),
            },
            None => konst,
        };
        // + the idle-oscillation OFFSET (C1 compose, scenery-idle-oscillation). No oscillator on this prop ⇒
        // return `base` EXACTLY — a `base + 0.0` would flip a `-0.0` base to `+0.0`, a byte change that would
        // break the byte-identical-when-absent baseline; so we branch, not add zero.
        match obj.oscillate.as_ref().and_then(|o| o.get(kind)) {
            Some(spec) => base + eval_oscillation(spec, core.time),
            None => base,
        }
    }
}

/// One card's rest basis: its right axis and its facing, in world x/z, BEFORE the card's own yaw.
/// `Basis::road` derives both from one track sample — today's billboard frame, right = N(s) and
/// facing = T(s). `lib-world-objects` Phase 2 adds the placed path's `Basis::WORLD` (decision 20:
/// right = +X, facing = +Z at yaw 0).
pub(crate) struct Basis {
    right_x: f32,
    right_z: f32,
    facing_x: f32,
    facing_z: f32,
}

impl Basis {
    /// The world frame (decision 20): right = +X, facing = +Z before the card's own yaw. The placed
    /// path's rest basis — a placed card at yaw 0 faces +Z with its right along +X, which is the
    /// convention its conversion (`world_from_road`) and the pivot term are written against.
    const WORLD: Basis = Basis {
        right_x: 1.0,
        right_z: 0.0,
        facing_x: 0.0,
        facing_z: 1.0,
    };

    /// The road frame at one sample: right = N(s), facing = T(s) — the values `emit_card`'s basis
    /// mapping reads.
    fn road(lp: &TrackPoint) -> Basis {
        Basis {
            right_x: lp.right_x(),
            right_z: lp.right_z(),
            facing_x: lp.tangent_x(),
            facing_z: lp.tangent_z(),
        }
    }
}

/// One card's per-frame pose: the resolved angles, its scaled size, its rotation origin, and the
/// atlas block's UV rect `[u0, v0, u1, v1]` (top-left, bottom-right; v = 0 is the atlas TOP).
pub(crate) struct CardPose {
    yaw_deg: f32,
    pitch_deg: f32,
    roll_deg: f32,
    half_width: f32,
    height: f32,
    origin: [f32; 2],
    uv: [f32; 4],
}

/// The shared emit tail (`lib-world-objects` Phase 1): build one card's 4 corners and push its quad —
/// the ONE tail the road-frame path calls today and the placed path joins in Phase 2. The body is the
/// former inline block of `emit`, moved verbatim — rotation → basis mapping → pivot → corners →
/// per-corner near-clip cull → `push_quad4!` — arithmetic order unchanged, so `lib-baseline-gate`
/// stays green with no bless.
///
/// `basis` is the card's rest frame (`Basis::road(lp)` today); `foot` is the card's foot point
/// (`lp.center + N(s)·lateral`, `y = sample.y + elevation`). The pivot term Δ measures how far the
/// `rotation_origin` point moved FROM ITS REST place, so each basis keeps its own rest orientation —
/// the road card rests facing T(s). Phase 2's placed card rests facing +Z (decision 20), which is why
/// its conversion carries its own `px·(N(s) − X̂)` foot term.
pub(crate) fn emit_card(
    buf: &mut Vec<f32>,
    cam: &Camera,
    basis: &Basis,
    foot: Vec3,
    pose: &CardPose,
) {
    let CardPose {
        yaw_deg,
        pitch_deg,
        roll_deg,
        half_width: half_w,
        height,
        origin,
        uv,
    } = *pose;
    // 3-axis rotation (v1.4, guar. 10): YAW about world-up, PITCH about the card's right axis, ROLL
    // about its facing normal. The card's local frame is ê_x = right = right_unrot, ê_y = world-up,
    // ê_z = facing = facing_unrot. `rotate` turns a local offset (vx along right, vy up, vz facing)
    // by roll → pitch → yaw; we rotate the local card axes — (1,0,0) = right, (0,1,0) = up — then map
    // them to world via the frame → right'/up'. A corner is foot + lx·right' + ly·up' (lx the
    // half-width, ly the height), pivoting about the base foot-center. At pitch = roll = 0 this
    // collapses to the v1.1 yaw formula BYTE-for-byte (rotate ⇒ right' = right·cy + facing·sy,
    // up' = world-up).
    let (sy, cy) = yaw_deg.to_radians().sin_cos();
    let (sp, cp) = pitch_deg.to_radians().sin_cos();
    let (sr, cr) = roll_deg.to_radians().sin_cos();
    let rotate = |vx: f32, vy: f32, vz: f32| {
        let (x1, y1, z1) = (cr * vx - sr * vy, sr * vx + cr * vy, vz); // roll about ê_z (facing)
        let (x2, y2, z2) = (x1, cp * y1 - sp * z1, sp * y1 + cp * z1); // pitch about ê_x (right)
        (cy * x2 - sy * z2, y2, sy * x2 + cy * z2) // yaw about ê_y (up)
    };
    let (ax, ay, az) = rotate(1.0, 0.0, 0.0); // rotated card-RIGHT, in (ê_x, ê_y, ê_z) coords
    let (bx, by, bz) = rotate(0.0, 1.0, 0.0); // rotated card-UP
    // Map the rotated local axes to world via the frame (ê_x = right, ê_y = up, ê_z = facing).
    let (rx, rz, tx, tz) = (basis.right_x, basis.right_z, basis.facing_x, basis.facing_z);
    let right_w = Vec3 {
        x: ax * rx + az * tx,
        y: ay,
        z: ax * rz + az * tz,
    };
    let up_w = Vec3 {
        x: bx * rx + bz * tx,
        y: by,
        z: bx * rz + bz * tz,
    };
    // Pivot the WHOLE 3-axis rotation about `rotationOrigin` (guar. 10). Rotating a rigid card about a
    // pivot P only TRANSLATES each corner by Δ = how far P's chosen local point moved under R:
    //   corner = corner_v14 + px·(right_unrot − right_w) + py·(up − up_w)
    // where corner_v14 = foot + lx·right_w + ly·up_w is the v1.4 (foot-pivot) corner and (px, py) is
    // the origin in card-LOCAL metres. At zero rotation right_w = right_unrot and up_w = up EXACTLY
    // (the `rotate` closure returns (1,0,0)/(0,1,0) with no rounding) ⇒ Δ = 0 ⇒ byte-identical for
    // ANY origin (the pivot moves only a ROTATED card); at the default [0.5,0], px = py = 0 ⇒ Δ = 0 ⇒
    // the v1.4 emit byte-for-byte. Adding Δ LAST keeps corner_v14 the untouched v1.4 sum.
    let [origin_x, origin_y] = origin; // [0,1]×[0,1], validated (O11)
    let px = (origin_x - 0.5) * 2.0 * half_w; // originX 0.5 = center ⇒ px 0; 0/1 = ∓half_w (card edges)
    let py = origin_y * height; // originY 0 = foot ⇒ py 0; 1 = top
    // Δ = px·(right_unrot − right_w) + py·(up_unrot − up_w). right_unrot = (rx, 0, rz) — the basis's
    // own right axis; up_unrot = world-up = (0, 1, 0). Once per card (not per corner) — +6 mul / +6
    // add, negligible.
    let dx = px * (rx - right_w.x) + py * (0.0 - up_w.x);
    let dy = px * (0.0 - right_w.y) + py * (1.0 - up_w.y);
    let dz = px * (rz - right_w.z) + py * (0.0 - up_w.z);
    // A world corner at half-width offset `lx` (along right') and height `ly` (along up'), pivoted.
    let corner = |lx: f32, ly: f32| Vec3 {
        x: foot.x + lx * right_w.x + ly * up_w.x + dx,
        y: foot.y + lx * right_w.y + ly * up_w.y + dy,
        z: foot.z + lx * right_w.z + ly * up_w.z + dz,
    };
    let off_l = -half_w; // left edge of the card (along right')
    let off_r = half_w; // right edge

    // Per-corner near-clip cull. project-in-shader: no per-corner PROJECTION here anymore — the
    // vertex shader projects the raw world-space corners (its behind-camera safety net is the
    // per-vertex branchless step(), the road/field twin). But the near-clip DECISION stays in Rust
    // (the RFC's own architecture: Rust resolves the cz-dependent decisions — the sort key, the
    // far/"past" culls above — GPU only does the final per-vertex projection). It has to: a GLSL
    // vertex invocation sees ONE vertex, not its quad's siblings, so it structurally cannot express
    // "drop the WHOLE card if ANY corner is unsafe" — only Rust, which builds all 4 corners together,
    // can. Skipping this would let a wide/rotated card blow up `scale = CAMERA_DEPTH / cz` in the
    // shader for just the one corner whose cz dipped inside NEAR_PLANE (the foot-only sort-pass
    // filter above is sound but incomplete — see
    // `feedback_near_clip_cull_needs_per_corner.md`), splaying the quad into a screen-spanning wedge
    // instead of vanishing.
    let bl = corner(off_l, 0.0);
    let br = corner(off_r, 0.0);
    let tl = corner(off_l, height);
    let tr = corner(off_r, height);
    if [bl, br, tl, tr].iter().any(|c| cam.depth(*c) < NEAR_PLANE) {
        return;
    }

    // record = [cornerX, cornerY, cornerZ, u, v] — WORLD-SPACE + RAW (unscaled) u/v; the shader
    // projects the corner and multiplies u/v by its own computed `scale` (the field ÷scale idiom,
    // OQ7 — same math, only relocated CPU → GPU). TOP corners carry v0 (atlas top), BOTTOM v1
    // (atlas bottom) — the unflipped upload, unchanged.
    let vert = |corner: Vec3, u: f32, v: f32| [corner.x, corner.y, corner.z, u, v];
    // quad-index-buffer Phase 5: 4 unique corners (BL,BR,TR,TL) via push_quad4! — TOP corners
    // carry v0 (atlas top), BOTTOM v1 (unflipped).
    let [u0, v0, u1, v1] = uv;
    push_quad4!(
        buf,
        &vert(bl, u0, v1),
        &vert(br, u1, v1),
        &vert(tr, u1, v0),
        &vert(tl, u0, v0),
    );
}
