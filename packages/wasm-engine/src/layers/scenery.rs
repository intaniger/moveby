//! `struct SceneryLayer` and its whole `impl`: the roadside billboards — their config, the per-frame
//! emit, and the reused vertex store. A track with no scenery has no scenery layer. It reads the core and
//! no other layer (lib-core-and-layers).

use crate::camera::Camera;
use crate::base::consts::{NEAR_PLANE, SCENERY_FLOATS_PER_VERTEX, VERTS_PER_QUAD_INDEXED};
use crate::layers::scenery::schema::{SceneryConfig, SceneryError, SceneryObject, validate_scenery};
use crate::core::Core;
use crate::base::atlas::grid_cell_uv;
use crate::macros::push_quad4;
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
    /// `(N_objects + N_placed) · VERTS_PER_QUAD_INDEXED · SCENERY_FLOATS_PER_VERTEX` — the scenery's
    /// per-frame worst case, computed once by `new`. Sizes `vbuf` AND the GL scenery store (`max_scenery_draw_bytes`).
    pub(crate) max_floats: usize,
    /// emit-hotpath-bounds §② — direct-address table `sprite id → palette index` (into `config.sprites`),
    /// built ONCE by `new` so the per-frame billboard emit joins each object to its sprite in O(1)
    /// instead of an O(P) linear scan. Sized to the atlas grid (`cols·rows`); `u32::MAX` marks an empty cell.
    /// Private layer state.
    sprite_index: Vec<u32>,
}

/// One scenery card's per-frame sort-order entry (`SceneryLayer::emit`'s `order`). Road-frame cards
/// carry the object and its `TrackPoint`, so the build pass samples the route once. Placed cards carry
/// their pose — every value arrived in the block (lib-world-objects Decision 1).
enum SceneryOrderEntry<'a> {
    /// (cz, object, sample)
    Road(f32, &'a SceneryObject, TrackPoint),
    /// A placed card: cz + the pose + the foot point from the record.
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
    /// Validate (O-codes) and s-sort the config against the route, then size every store — the
    /// SINGLE site for the `config` ↔ `max_floats` ↔ `vbuf` invariant (§1: state confined behind one seam),
    /// shared by `Engine::from_parts` (the JS path) and `demo_with_scenery` (the `tests/` path). The store
    /// is sized to the per-frame worst case `(N_objects + N_placed) · VERTS_PER_QUAD_INDEXED ·
    /// SCENERY_FLOATS_PER_VERTEX` (every road-frame and placed card visible at once — quad-index-buffer
    /// Phase 5: scenery emits 4 unique corners/object via `push_quad4!`, not 6), so `vbuf` never reallocates ⇒ the
    /// `fill_scenery_and_view` `unsafe` view's backing pointer is stable (the field layer's `vbuf` twin).
    /// This is also OQ1's resolved capacity formula — the fail-loud Uint16 guard (Phase 6, JS) is what
    /// actually protects this count against the 16,383-quad index cap; this sizing is unaffected by it.
    pub(crate) fn new(core: &Core, config: SceneryConfig) -> Result<SceneryLayer, SceneryError> {
        let validated = validate_scenery(config, core.track_length())?;
        // Road-frame and placed cards share the one store: a placed card draws through it too.
        let max_floats = (validated.objects.len() + validated.placed.len())
            * VERTS_PER_QUAD_INDEXED
            * SCENERY_FLOATS_PER_VERTEX;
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
            sprite_index,
            config: validated,
        })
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
    /// tracks are small: `track.bin` holds 193, Decision 5), camera depth only. No `s` window: a
    /// placed object has no `s`, so this pass runs even when the road part found no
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
    /// deterministic (§11). A card whose `cz` exceeds the engine's far bound (`cull_max_cz`, the
    /// view distance's) is dropped (object-far-cull.md) —
    /// the `s`-window above is only an arc-length PROXY for camera distance; this is the actual
    /// camera-relative bound, using the SAME `cz` already computed for the sort key. The `s`-window
    /// starts ahead of the player, so a road card behind the player never enters. The PLACED path has
    /// no `s` window (no `s` to test) — that difference is by design (Decision 5).
    pub(crate) fn emit(&self, core: &Core, values: &[f32], buf: &mut Vec<f32>) {
        let scenery = &self.config;
        let cam = core.camera_at(&core.sample(core.position));
        // The engine's own far bound (object-far-cull.md's ONE name, derived from the view distance).
        let cull_max_cz = core.view_distance.cull_max_cz();

        // ── The road-frame part ── (lib-core-and-layers, byte-identical).
        let mut order = self.road_order(core, &cam);

        // ── The placed part ── (lib-world-objects, Decision 5). `check_values` has bounded every
        // value already (finite; sizes and `scale` ≥ 0 — a 0 hides the card; the pivot in 0..=1),
        // so the pass reads them as found; the value entry (`adopt_value_block`) validated
        // all-or-nothing before any of them landed.
        let assets = scenery.assets.len();
        for (index, placed) in scenery.placed.iter().enumerate() {
            let record_at = assets * 2 + index * 9;
            let record = &values[record_at..record_at + 9];
            let [x, y, z, yaw, pitch, roll, scale, origin_x, origin_y] = *record else {
                unreachable!("a placed record is exactly 9 f32 (Decision 7's stride)");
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
            // `scale = CAMERA_DEPTH / cz` blow-up (cz→0⁺ ⇒ scale→∞), `cull_max_cz` the far side
            // (object-far-cull.md). Sound but incomplete — `emit_card`'s per-corner check stays
            // authoritative (a wide/rotated card's corner can dip inside NEAR_PLANE when its foot
            // clears it).
            if !(NEAR_PLANE..=cull_max_cz).contains(&cz) {
                continue;
            }
            // The ½-texel-inset UV rect of the asset's block — the sprite join's UV twin
            // (`grid_cell_uv`; v = 0 is the atlas TOP, unflipped upload).
            let uv = grid_cell_uv(asset.cell, asset.cell_span, &scenery.atlas);
            order.push(SceneryOrderEntry::Placed {
                cz,
                pose: CardPose {
                    // Decision 34: the record's yaw is CLOCKWISE world yaw (+π/2 faces +X); the
                    // rotation code's ψ is today's counter-clockwise sign — negate once (ST1).
                    yaw: -yaw,
                    pitch,
                    roll,
                    half_width: width * scale * 0.5,
                    height: height * scale,
                    // The pivot is a value of THIS frame (scene-wasm-handoff, decision 75): a pivot
                    // that follows an input animates.
                    origin: [origin_x, origin_y],
                    uv,
                },
                foot,
            });
        }

        // Back-to-front order (contract guar. 6, the doc above): farthest card emitted first.
        order.sort_by(|a, b| b.cz().total_cmp(&a.cz()));

        for entry in &order {
            match entry {
                // A placed card: every value arrived in the block — the pose was built during the
                // admission pass above (Decision 1).
                SceneryOrderEntry::Placed { pose, foot, .. } => {
                    emit_card(buf, &cam, &Basis::WORLD, *foot, pose);
                }
                SceneryOrderEntry::Road(_, obj, lp) => {
                    self.emit_road_card(buf, &cam, obj, lp);
                }
            }
        }
    }

    /// The road-frame cards' unsorted order entries (lib-core-and-layers, moved verbatim by Phase 2's
    /// merge): the `s` window's in-view slice, camera-cull-filtered. EMPTY when the player is past the
    /// track's end or nothing is in the window — the placed part still runs (Q30 (a)). One small
    /// per-frame Vec over the in-view slice (bounded by N_objects, small), grown from empty — NOT the
    /// zero-copy `vbuf` (that stays alloc-free). It is a known remaining per-frame allocation, the same
    /// shape the field emit had before emit-hotpath-bounds §③ removed its `ids` Vec; removing this one
    /// the same way is a perf change that waits for a profile (the 2026-11-29 review left it, note N1).
    fn road_order<'a>(&'a self, core: &Core, cam: &Camera) -> Vec<SceneryOrderEntry<'a>> {
        let scenery = &self.config;
        // The engine's own far bound (object-far-cull.md's ONE name, derived from the view distance).
        let cull_max_cz = core.view_distance.cull_max_cz();
        let Some((w_lo, w_hi, _, _)) = core.visible_window() else {
            return Vec::new(); // player past the track end → nothing visible
        };

        // Cull to the visible window — the s-sorted objects make this a binary-search slice (the road /
        // field walk). Strict bounds: a card exactly at an edge would project off-screen / unstably.
        let lo = scenery.objects.partition_point(|o| o.s <= w_lo);
        let hi = scenery.objects.partition_point(|o| o.s < w_hi);

        // Back-to-front order (contract guar. 6). Each entry carries its TrackPoint so the card build
        // does not sample again. cz is height-independent, so base.y here is immaterial to the key; it
        // is the true foot point for clarity.
        scenery.objects[lo..hi]
            .iter()
            .map(|obj| {
                let lp = core.sample(obj.s);
                let base = Vec3 {
                    x: lp.center.x + lp.right_x() * obj.lateral,
                    y: lp.center.y + obj.elevation_m, // cz-immaterial (forward.y = 0); the constant foot point
                    z: lp.center.z + lp.right_z() * obj.lateral,
                };
                (cam.depth(base), obj, lp)
            })
            // Camera-relative far cull (object-far-cull.md) AND near-clip cull: a card whose foot sits
            // closer than NEAR_PLANE has `scale = CAMERA_DEPTH / cz` blow up (cz→0⁺ ⇒ scale→∞) in the
            // vertex shader — NOT caught by its `step(1e-4, cz)` safety net (1e-4, tuned for the pure
            // behind-camera case, far too permissive for this). A sound but INCOMPLETE pre-filter: see
            // the authoritative per-corner check below (a wide/rotated card's corner can dip inside
            // NEAR_PLANE even when its foot clears it — this catches the common case cheaply).
            .filter(|&(cz, ..)| (NEAR_PLANE..=cull_max_cz).contains(&cz))
            .map(|(cz, obj, lp)| SceneryOrderEntry::Road(cz, obj, lp))
            .collect()
    }

    /// Build ONE road-frame card (lib-core-and-layers): join the object to its sprite and hand the
    /// shared tail (`emit_card`) the road basis.
    fn emit_road_card(&self, buf: &mut Vec<f32>, cam: &Camera, obj: &SceneryObject, lp: &TrackPoint) {
        let scenery = &self.config;
        // O5: a scale of 0 is legal and means "hidden" — skip the draw.
        if obj.scale == 0.0 {
            return;
        }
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
        let half_w = sprite.world_size[0] * obj.scale * 0.5;
        let height = sprite.world_size[1] * obj.scale;
        let base_y = lp.center.y + obj.elevation_m; // ride the graded surface (+ optional lift)

        let foot = Vec3 {
            x: lp.center.x + lp.right_x() * obj.lateral, // base foot-center (the v1.4 pivot)
            y: base_y,
            z: lp.center.z + lp.right_z() * obj.lateral,
        };
        emit_card(
            buf,
            cam,
            &Basis::road(lp),
            foot,
            &CardPose {
                yaw: obj.rotation_deg.to_radians(),
                pitch: obj.pitch_deg.to_radians(),
                roll: obj.roll_deg.to_radians(),
                half_width: half_w,
                height,
                origin: obj.rotation_origin, // [0,1]×[0,1], validated (O11)
                uv: [u0, v0, u1, v1],
            },
        );
    }

    /// This layer's slice length in the frame's value block (lib-world-objects, Decision 7; the
    /// record grew to 9 in scene-wasm-handoff, decision 75): 2 per asset (`width`, `height`), then
    /// 9 per placed object (`x, y, z, yaw, pitch, roll, scale, origin_x, origin_y`; the record's
    /// `yaw`, `pitch` and `roll` are radians — decision 115).
    pub(crate) fn value_len(&self) -> usize {
        self.config.assets.len() * 2 + self.config.placed.len() * 9
    }

    /// Validate this layer's slice of a would-be value block (lib-world-objects, Decision 8 —
    /// decisions 36 + 60, and 75): every value finite; an asset size below 0 rejected; a placed
    /// `scale` below 0 rejected; a pivot part outside 0..=1 rejected (the O11 bound, moved to the
    /// frame — the pivot must lie ON the card, and it is never clamped). A size of 0 and a `scale`
    /// of 0 are LEGAL (they hide the card). Returns the first bad value's index in the BLOCK
    /// (`base` plus the offset into this slice), so the library can name the leaf. Pure — the entry
    /// validates BEFORE it copies (all-or-nothing).
    pub(crate) fn check_values(&self, values: &[f32], base: usize) -> Result<(), usize> {
        debug_assert_eq!(values.len(), self.value_len());
        let asset_values = self.config.assets.len() * 2;
        for (i, size) in values[..asset_values].iter().enumerate() {
            if !size.is_finite() || *size < 0.0 {
                return Err(base + i);
            }
        }
        for (object, record) in values[asset_values..].chunks_exact(9).enumerate() {
            let record_at = base + asset_values + object * 9;
            for (j, value) in record[..6].iter().enumerate() {
                if !value.is_finite() {
                    return Err(record_at + j);
                }
            }
            let scale = record[6];
            if !scale.is_finite() || scale < 0.0 {
                return Err(record_at + 6);
            }
            for (j, part) in record[7..].iter().enumerate() {
                if !part.is_finite() || !(0.0..=1.0).contains(part) {
                    return Err(record_at + 7 + j);
                }
            }
        }
        Ok(())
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

/// One card's per-frame pose: its angles in RADIANS (decision 115 — the placed record's own unit;
/// the road path converts its degree fields at its call site), its scaled size, its rotation origin,
/// and the atlas block's UV rect `[u0, v0, u1, v1]` (top-left, bottom-right; v = 0 is the atlas TOP).
pub(crate) struct CardPose {
    yaw: f32,
    pitch: f32,
    roll: f32,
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
        yaw,
        pitch,
        roll,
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
    let (sy, cy) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    let (sr, cr) = roll.sin_cos();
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
    // [0,1]×[0,1] on the card: O11 for a road card, `check_values` for a placed one.
    let [origin_x, origin_y] = origin;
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
    // far cull above — GPU only does the final per-vertex projection). It has to: a GLSL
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
