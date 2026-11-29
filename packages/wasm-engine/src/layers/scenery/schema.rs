//! SCENERY schema — the billboard contract (engine-scenery-objects.v1 §4/§5): `Sprite`,
//! `SceneryObject`, `SceneryConfig`, the O-rules and their error type, behind the pure
//! `validate_scenery` seam. The animation TYPES live in `anim/`; this file holds scenery's
//! own rules ABOUT them (O9's `osc_bad`, O10's `shape_bad`).

use crate::anim::schema::{
    Driver, Oscillation, PropKind, SceneryAnimation, SceneryOscillation, SceneryShape,
    ShapeVar, SHAPE_DOMAIN_SAMPLES, SHAPE_POSITION_SAMPLES, anim_bad,
};
use crate::base::atlas::AtlasGrid;
use crate::base::expr::{self, VarSpelling};

/// One sprite USED by the scene: a grid INDEX into the atlas + the world size the grid cannot give
/// (engine-scenery-objects.v1 §4). `pub` fields: the `tests/` idiom + read by the emit. A missing
/// required key throws at decode.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sprite {
    /// grid index, `0 ≤ sprite < cols*rows` — identity AND (via the grid) the UV rect.
    pub sprite: u16,
    /// `[width_m, height_m]` — author-set semantic size (a tree ≠ a cone ≠ a gantry).
    pub world_size: [f32; 2],
    /// v1.2 (scenery-atlas-cells) — the `[span_cols, span_rows]` BLOCK of cells this sprite spans from its
    /// `sprite` (top-left) cell; default `[1, 1]` = a single cell (byte-identical to v1.1). UV = the block's
    /// OUTER rect, ½-texel inset on the outer edges only (`grid_cell_uv`). O7: the block must fit the grid.
    pub cell_span: [u32; 2],
}

/// One billboard, placed individually by JS (engine-scenery-objects.v1 §4). The SAME record for every
/// object — overhead is just `lateral 0` + `elevationM = clearance` + a wide sprite (§1b; no enum).
/// No longer `Copy` since v1.6: `shape` owns compiled `ExprProgram`s (heap `Vec<Instr>`, the
/// RFC-ratified sketch) — construction-built, immutable, read by-ref on the emit path (never copied
/// per frame), so `Clone` is the honest bound.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneryObject {
    /// arc-length along the road (m), `0 ≤ s ≤ track_length`.
    pub s: f32,
    /// SIGNED metres from the centreline (− left, + right; 0 = over the road).
    pub lateral: f32,
    /// grid index into the atlas — joins to a `Sprite` (the declared-index check, O3).
    pub sprite: u16,
    /// lift above the shoulder ground (m); default 0 = on the graded surface; signed.
    pub elevation_m: f32,
    /// multiplier on the sprite's `worldSize`; default 1.0.
    pub scale: f32,
    /// yaw about world-up (degrees); default 0 = down-road facing (today). Positive = clockwise from
    /// above (`right → tangent`). Validated finite (O6); any finite degree is legal (heading wraps).
    pub rotation_deg: f32,
    /// v1.4 — pitch about the card's right axis (degrees); default 0 = upright. Validated finite (O6).
    pub pitch_deg: f32,
    /// v1.4 — roll about the card's facing normal (degrees); default 0 = upright. Validated finite (O6).
    pub roll_deg: f32,
    /// v1.x (scenery-rotation-origin) — the PIVOT the 3-axis rotation turns about, in the card's own plane,
    /// CSS `transform-origin` convention: `originX ∈ [0,1]` (0 left edge, 0.5 center, 1 right), `originY ∈
    /// [0,1]` (0 foot, 1 top). Default `[0.5, 0]` = bottom-center = the v1.4 foot pivot ⇒ byte-identical (the
    /// origin cancels at zero rotation — it perturbs only a ROTATED card). Bounded to the card (O11) so the
    /// off-foot translation stays ≤ card-size (the accepted cull residual). STATIC (not animatable): the
    /// angles animate, the point they turn about does not.
    pub rotation_origin: [f32; 2],
    /// v1.3 — optional per-property springs (scenery-object-animation.md). `None` ⇒ every property stays
    /// its constant: byte-identical to v1.2 (guarantee 6.1 / 12). `Option<SceneryAnimation>` is `Copy`
    /// (the whole chain is `Copy`).
    pub animate: Option<SceneryAnimation>,
    /// v1.x (scenery-idle-oscillation) — optional per-property LFO (perpetual ambient loop), COMPOSED onto
    /// `animate`/base: `final = base + amplitude·wave` (C1, always-on; OQ2⊗OQ4). `None` ⇒ byte-identical.
    /// `Copy` (6 × `Option<Oscillation>`, all `Copy`).
    pub oscillate: Option<SceneryOscillation>,
    /// v1.6 (scenery-shape-equation) — optional equation-shaped POSITIONAL props: each of `s`/`lateral`/
    /// `elevationM` may instead be DERIVED each frame as `y = f(variable)` from the shared `t` track or
    /// the vehicle's `position` (guarantee 13). `None` ⇒ byte-identical (6.1). Owning the compiled
    /// programs (heap) is what ends `SceneryObject`'s `Copy` — see the struct doc.
    pub shape: Option<SceneryShape>,
}

/// One LOOK a placed object binds to (lib-world-objects, Decision 1): the atlas cell and block
/// span an asset gives its objects, WITHOUT a size — a placed object's size is per-frame values
/// (`width`, `height` in the value block), so unlike `Sprite` there is no `world_size` here.
/// `pub` fields: the `tests/` idiom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneryAsset {
    /// grid index of the block's TOP-LEFT cell — identity AND (via the grid) the UV rect.
    pub cell: u16,
    /// `[span_cols, span_rows]` — the block this asset covers (the `Sprite::cell_span` twin;
    /// O12: the block must fit the grid).
    pub cell_span: [u32; 2],
}

/// One PLACED object's static row (lib-world-objects, Decision 1): which asset it binds to, and
/// the pivot its rotation turns about. Everything else — `x, y, z, yaw, pitch, roll, scale` —
/// arrives PER FRAME in the value block (7 `f32` per record, Decision 7), so there is no `s`, no
/// lateral, no animation: the scene owns the values, the engine only culls, sorts and draws.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacedObject {
    /// index into `SceneryConfig::assets` — the join key (the `SceneryObject::sprite` → `Sprite`
    /// twin; O13: the asset must be declared).
    pub asset: u16,
    /// the pivot the 3-axis rotation turns about, in the card's own plane — the
    /// `SceneryObject::rotation_origin` twin, same CSS convention and the same O11 bound
    /// (finite, `[0,1]×[0,1]`; the pivot must lie ON the card).
    pub rotation_origin: [f32; 2],
}

/// The `scenery` construction-config member (engine-scenery-objects.v1 §4): the one grid atlas, the
/// per-used-index world sizes, and the flat JS-authored object list. Validated + s-sorted at construction
/// (`validate_scenery`). `lib-world-objects` adds the placed path beside it: `assets` (the looks) and
/// `placed` (the static rows) — Decision 1; `resume-on-moveby` deletes the road-frame part later.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneryConfig {
    pub atlas: AtlasGrid,
    pub sprites: Vec<Sprite>,
    pub objects: Vec<SceneryObject>,
    /// The placed path's asset table (Decision 1). Empty ⇒ no placed entry can be declared (O13).
    pub assets: Vec<SceneryAsset>,
    /// The placed entries in track order (Decision 1) — the order the value block's records follow
    /// (Decision 7: the engine's slices follow the track's order).
    pub placed: Vec<PlacedObject>,
}

/// Why a `scenery` config was rejected (O1–O11, engine-scenery-objects.v1 §5; O7 reuses O2's code). A pure
/// Rust error (not `JsError`) so
/// `validate_scenery` is a `cargo test` seam to the EXACT rule; `from_parts` maps it to a short STABLE
/// JS code (no `.wasm` prose — apps/studio translates it, like FieldError).
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum SceneryError {
    AtlasDims, // O1: cols/rows/px < 1, px not a whole number of cells, or more cells than a u16 sprite id can name
    Sprite,    // O2: a sprites[] entry — index out of grid / duplicate / non-positive or non-finite size
    ObjectSprite, // O3: an object's sprite not declared in sprites[] (the join key)
    ObjectS,   // O4: object.s out of [0, track_length] / non-finite; or lateral|elevationM non-finite
    Scale,     // O5: object.scale < 0 or non-finite (0 is legal: "hidden" — the emit skips its draw)
    RotationNotFinite, // O6: object.rotationDeg non-finite (NaN / ±∞)
    Anim, // O8 (v1.3): a PropertyAnimation with non-finite from/to/at, or response_* ≤ 0 / non-finite.
    // (O7 = the v1.2 cellSpan block-fits-grid check; it REUSES this SCENERY_SPRITE code by extending
    // the O2 sprite-entry loop, so it is no enum variant of its own. Unknown preset/driver is a decode
    // boundary error, the Side/anchor type-validity precedent, NOT an O8 row.)
    Osc, // O9 (idle oscillation): an Oscillation with non-finite amplitude/phase, period ≤ 0 / non-finite;
    // or scale BOTH sprung AND oscillating (single-channel); or an oscillating scale with base −
    // |amplitude| ≤ 0 (would invert/collapse the card).
    Shape, // O10 (v1.6 shape): a binding's variable spelling ≠ its declared source (or `x` — sourceless
           // in v1); a shaped prop also carrying animate/oscillate (single-channel); the `t` spec ⊕
           // `x:"t"` bindings unpaired; bad ShapeParam numerics (range/at/over); or a non-finite f(vᵢ)
           // on the per-source sampled span. Parse/caps failures throw EARLIER, at the decode boundary
           // (the O8 `> 8`-keyframes bounded-config precedent).
    Origin, // O11 (scenery-rotation-origin): rotationOrigin non-finite, OR originX / originY outside [0, 1]
            // (the pivot must lie ON the card). Unlike O5/O6 this is NOT a convenience range — the bound is
            // load-bearing: an off-foot pivot translates the card off its foot-keyed cz sort/cull anchor, and
            // [0,1]×[0,1] keeps that translation ≤ card-size (the residual a yawed card already lives with).
    Asset,  // O12 (lib-world-objects): a SceneryAsset — its cell out of the grid, or its block not
            // fitting (the O2/O7 twins, on the asset's own table).
    Placed, // O13 (lib-world-objects): a PlacedObject — its asset not declared (the join key, the
            // O3 twin), or its rotation origin off the card (the O11 twin, finite + [0,1]×[0,1]).
}

impl SceneryError {
    pub(crate) fn code(self) -> &'static str {
        match self {
            SceneryError::AtlasDims => "SCENERY_ATLAS",
            SceneryError::Sprite => "SCENERY_SPRITE",
            SceneryError::ObjectSprite => "SCENERY_OBJECT_SPRITE",
            SceneryError::ObjectS => "SCENERY_OBJECT_S",
            SceneryError::Scale => "SCENERY_SCALE",
            SceneryError::RotationNotFinite => "SCENERY_ROTATION",
            SceneryError::Anim => "SCENERY_ANIM",
            SceneryError::Osc => "SCENERY_OSC",
            SceneryError::Shape => "SCENERY_SHAPE",
            SceneryError::Origin => "SCENERY_ORIGIN",
            SceneryError::Asset => "SCENERY_ASSET",
            SceneryError::Placed => "SCENERY_PLACED",
        }
    }
}

/// Validate the `scenery` config (O1–O11 — the FIRST failure returns, atomic, contract §5) and SORT its
/// objects by `s` (so the per-frame window is a binary-search slice, like the road/field).
/// A PURE fn of `(scenery, track_length)` — the `cargo test` seam for the error model (§1: validation
/// behind a pure fn). `pub`: the `tests/` idiom, not a JS export.
pub fn validate_scenery(
    mut scenery: SceneryConfig,
    track_length: f32,
) -> Result<SceneryConfig, SceneryError> {
    let atlas = scenery.atlas;
    // O1 — atlas dims ≥ 1, px a whole number of cells (cells must be whole texels — the ½-texel inset,
    // ST2, needs cellPx = px / count to be integral), and no more cells than a sprite id can name.
    // `AtlasGrid::dims_bad` is the rule's one home (E6 reads it too).
    if atlas.dims_bad() {
        return Err(SceneryError::AtlasDims);
    }
    let cell_count = atlas.cell_count();
    // O2 — each sprite: index in the grid, no duplicate (an earlier entry with the same index), and a
    // positive finite world size.
    for (i, sp) in scenery.sprites.iter().enumerate() {
        let duplicate = scenery.sprites[..i].iter().any(|o| o.sprite == sp.sprite);
        let bad_size = sp.world_size.iter().any(|&d| !d.is_finite() || d <= 0.0);
        // O7 (v1.2, scenery-atlas-cells) — the cellSpan block must FIT the grid from the sprite's cell:
        // each span ≥ 1, and col0 + span_cols ≤ cols ∧ row0 + span_rows ≤ rows. O7 REUSES SCENERY_SPRITE
        // (it extends this O2 sprite-entry check — no enum variant of its own). The sums are in u64 so a
        // hostile huge span FAILS LOUD here rather than overflowing u32 (col0 < cols by O1's cols ≥ 1, but
        // span_* is caller-supplied up to u32::MAX). `[1, 1]` (the default) always fits ⇒ no new rejection.
        let [span_cols, span_rows] = sp.cell_span;
        let col0 = u32::from(sp.sprite) % atlas.cols;
        let row0 = u32::from(sp.sprite) / atlas.cols;
        let bad_span = span_cols < 1
            || span_rows < 1
            || u64::from(col0) + u64::from(span_cols) > u64::from(atlas.cols)
            || u64::from(row0) + u64::from(span_rows) > u64::from(atlas.rows);
        if u32::from(sp.sprite) >= cell_count || duplicate || bad_size || bad_span {
            return Err(SceneryError::Sprite);
        }
    }
    // O3–O6 — each object, table order.
    for obj in &scenery.objects {
        // O3 — its sprite is declared in sprites[] (the join key, so the emit can read its worldSize).
        if !scenery.sprites.iter().any(|sp| sp.sprite == obj.sprite) {
            return Err(SceneryError::ObjectSprite);
        }
        // O4 — s within [0, track_length], and no non-finite in s / lateral / elevation. ±∞ is caught
        // here, not just NaN: an infinite position reaches the emit as inf/NaN corners the culls do not
        // drop (NaN comparisons are false), the O6 rule's own reason.
        if !obj.s.is_finite()
            || obj.s < 0.0
            || obj.s > track_length
            || !obj.lateral.is_finite()
            || !obj.elevation_m.is_finite()
        {
            return Err(SceneryError::ObjectS);
        }
        // O5 — a non-negative finite scale. 0 is legal (Tiger's call, 2026-08-05): an author who wants an
        // object hidden by default authors scale = 0 directly, instead of a workaround value like 0.01 that
        // still draws a (tiny) card. `SceneryLayer::emit` reads this same invariant to skip the draw
        // entirely on scale == 0 — no division by scale exists in the scenery path (world_size · scale is a
        // product, not a ratio), so a zero-area quad was already the harmless fallback; the explicit skip
        // just makes that intent visible instead of relying on a degenerate quad. +∞ would put the card's
        // corners at infinity (O6's garbage), so the check is `is_finite`, not `is_nan`.
        if !obj.scale.is_finite() || obj.scale < 0.0 {
            return Err(SceneryError::Scale);
        }
        // O6 — finite rotation angles (yaw / pitch / roll). Any finite degree is legal (wraps mod 360, no
        // range clamp); a non-finite value would make sincos NaN ⇒ garbage corners, so fail loud (§5).
        if !obj.rotation_deg.is_finite() || !obj.pitch_deg.is_finite() || !obj.roll_deg.is_finite()
        {
            return Err(SceneryError::RotationNotFinite);
        }
        // O8 (v1.3) — each animated property's spring is well-formed (finite from/to/at, a positive finite
        // response scale — BOTH knobs checked, the active one chosen by `driver` downstream). The animatable
        // SET is the fixed `props()` order (OQ4 open-for-extension). Unknown preset/driver was rejected at
        // decode (§5 note). A build-time author error ⇒ fail loud.
        if obj.animate.as_ref().is_some_and(|anim| {
            PropKind::ALL
                .iter()
                .filter_map(|&kind| anim.get(kind).as_ref())
                .any(anim_bad)
        }) {
            return Err(SceneryError::Anim);
        }
        // O9 (idle oscillation) — each oscillator numerically well-formed (finite amplitude/phase, period > 0),
        // PLUS the `scale` rules: single-channel (scale can't be BOTH sprung and oscillating — keeps the domain
        // guard a per-channel check) and the domain guard (an oscillating scale must keep base − |amplitude| > 0,
        // else a non-positive scale inverts / collapses the card). The 5 unbounded props compose freely.
        if let Some(osc) = &obj.oscillate {
            if PropKind::ALL
                .iter()
                .filter_map(|&kind| osc.get(kind))
                .any(osc_bad)
            {
                return Err(SceneryError::Osc);
            }
            if let Some(scale_osc) = osc.get(PropKind::Scale) {
                let scale_also_sprung = obj
                    .animate
                    .as_ref()
                    .is_some_and(|a| a.get(PropKind::Scale).is_some());
                if scale_also_sprung || obj.scale - scale_osc.amplitude.abs() <= 0.0 {
                    return Err(SceneryError::Osc);
                }
            }
        }
        // O10 (v1.6 shape) — the cross-field shape rules; parse/caps failures already threw at the
        // decode boundary, so here every program is compiled and capped.
        if obj
            .shape
            .as_ref()
            .is_some_and(|shape| shape_bad(shape, obj, track_length))
        {
            return Err(SceneryError::Shape);
        }
        // O11 (scenery-rotation-origin) — the pivot must lie ON the card: finite AND originX, originY ∈ [0,1].
        // The bound is load-bearing (not a convenience clamp like O5/O6): an off-foot pivot TRANSLATES the
        // rendered card off its foot-keyed cz sort/cull anchor, and [0,1]×[0,1] keeps that translation ≤
        // card-size — the residual a yawed card already lives with. Out of range ⇒ fail loud (§5), not clamp.
        let [origin_x, origin_y] = obj.rotation_origin;
        if !origin_x.is_finite()
            || !origin_y.is_finite()
            || !(0.0..=1.0).contains(&origin_x)
            || !(0.0..=1.0).contains(&origin_y)
        {
            return Err(SceneryError::Origin);
        }
    }
    // O12 (lib-world-objects) — each ASSET: its cell in the grid and its block fitting, the O2/O7
    // twins on the asset's own table (every placed entry's `asset` index joins here, so a bad asset
    // would poison every card that binds it). The sums are in u64 like O7, so a hostile huge span
    // fails loud instead of overflowing u32.
    for asset in &scenery.assets {
        let col0 = u32::from(asset.cell) % atlas.cols;
        let row0 = u32::from(asset.cell) / atlas.cols;
        let [span_cols, span_rows] = asset.cell_span;
        let bad_block = span_cols < 1
            || span_rows < 1
            || u64::from(col0) + u64::from(span_cols) > u64::from(atlas.cols)
            || u64::from(row0) + u64::from(span_rows) > u64::from(atlas.rows);
        if u32::from(asset.cell) >= cell_count || bad_block {
            return Err(SceneryError::Asset);
        }
    }
    // O13 (lib-world-objects) — each PLACED entry: its asset declared (the join key, the O3 twin),
    // and its pivot on the card (the O11 twin — finite, [0,1]×[0,1]; the bound is load-bearing the
    // same way: an off-foot pivot translates the card off its cz sort/cull anchor).
    for placed in &scenery.placed {
        if placed.asset as usize >= scenery.assets.len() {
            return Err(SceneryError::Placed);
        }
        let [origin_x, origin_y] = placed.rotation_origin;
        if !origin_x.is_finite()
            || !origin_y.is_finite()
            || !(0.0..=1.0).contains(&origin_x)
            || !(0.0..=1.0).contains(&origin_y)
        {
            return Err(SceneryError::Placed);
        }
    }
    // Sort by s — the per-frame window is then a binary-search slice (the road/field idiom). total_cmp
    // is a total order on f32 (NaN already rejected by O4), so the sort is deterministic. The PLACED
    // entries keep track order: they have no `s`, and their block records follow this order (Decision 7).
    scenery.objects.sort_by(|x, y| x.s.total_cmp(&y.s));
    Ok(scenery)
}

/// True when an idle oscillator's numeric domain is bad (O9): non-finite amplitude/phase, or a period that is
/// non-finite or `≤ 0` (the `mod period` divide + a degenerate cycle). The `scale` single-channel + domain
/// rules are object-level (they need `obj.scale` / `obj.animate`), so they live inline in `validate_scenery`.
fn osc_bad(o: &Oscillation) -> bool {
    !o.amplitude.is_finite() || !o.phase.is_finite() || !o.period.is_finite() || o.period <= 0.0
}

/// A shape channel is malformed iff (O10, v1.6 — parse/caps already rejected at the decode boundary):
/// the `t` spec and the `x:"t"` bindings don't PAIR (either without the other — dead or dangling
/// config); the `ShapeParam` numerics are bad — `range` non-finite or `t0 ≥ t1`, `at` non-finite,
/// `over ≤ 0`/non-finite (each would poison `resolve_shape_t` into NaN, a silent garble — §7 fail-loud);
/// a shaped prop ALSO carries `animate`/`oscillate` (single-channel, OQ5 — one writer per value, incl.
/// the v1.7 keyframed animate); a binding's recorded variable SPELLING mismatches its declared source
/// (OQ4 strict: `t`-track ⇒ `t`, `position` ⇒ `s`; `x` is sourceless in v1 — the reserved coupling; a
/// constant expression records no spelling and binds to any source); or `f` is non-finite at any point
/// of the variable's per-source sampled span (OQ1: `t` exactly `[t0, t1]` at N = 257; `position` over
/// `[0, track_length]` at N = 1025 — the between-samples residual is documented + dev-asserted at emit).
fn shape_bad(shape: &SceneryShape, obj: &SceneryObject, track_length: f32) -> bool {
    const SHAPED: [PropKind; 3] = [PropKind::S, PropKind::Lateral, PropKind::ElevationM];
    // t ⊕ x:"t" pairing — a `t` spec with no consumer, or an `x:"t"` binding with no `t` spec.
    let uses_t = SHAPED
        .iter()
        .any(|&k| shape.get(k).is_some_and(|b| b.x == ShapeVar::T));
    if uses_t != shape.t.is_some() {
        return true;
    }
    // The t spec's numeric domain — guards resolve_shape_t's divide and the sample span below.
    if let Some(p) = &shape.t
        && (!p.range[0].is_finite()
            || !p.range[1].is_finite()
            || p.range[0] >= p.range[1]
            || !p.at.is_finite()
            || !p.over.is_finite()
            || p.over <= 0.0
            // A DISTANCE sweep's raw progress is construction-bounded: |position − s − at| ≤
            // track_length + |at| (both position and the anchor live on the track). Reject an `over`
            // so small the worst-case raw OVERFLOWS f32 — an infinite raw through the looped
            // `rem_euclid` wrap is NaN, a silent garbled card in release (§7; found by the
            // fail-loud review dimension). The time driver's clock is unbounded, so its residual is
            // handled at the wrap instead (resolve_shape_t saturates a non-finite wrap to t1).
            || (matches!(p.driver, Driver::Distance)
                && !((track_length + p.at.abs()) / p.over).is_finite()))
    {
        return true;
    }
    for kind in SHAPED {
        let Some(binding) = shape.get(kind) else {
            continue;
        };
        // single-channel: a shaped prop refuses its own spring AND its own LFO (OQ5).
        if obj.animate.as_ref().is_some_and(|a| a.get(kind).is_some())
            || obj
                .oscillate
                .as_ref()
                .is_some_and(|o| o.get(kind).is_some())
        {
            return true;
        }
        // strict source-matched spelling + the per-source sampled domain span.
        let (required, lo, hi, n) = match binding.x {
            // pairing was checked above, so `t` is Some for every T binding (the else is unreachable).
            ShapeVar::T => {
                let Some(p) = &shape.t else { return true };
                (VarSpelling::T, p.range[0], p.range[1], SHAPE_DOMAIN_SAMPLES)
            }
            ShapeVar::Position => (VarSpelling::S, 0.0, track_length, SHAPE_POSITION_SAMPLES),
        };
        if binding.program.spelling.is_some_and(|sp| sp != required) {
            return true;
        }
        if !expr::finite_over(&binding.program, lo, hi, n) {
            return true;
        }
    }
    false
}

