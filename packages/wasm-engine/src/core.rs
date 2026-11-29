//! `struct Core` and its whole `impl`: the state that every layer reads — the route's sample table, the
//! playhead (`position`, `time`), the transport (velocity, pause) and the viewport aspect — and the camera
//! queries that follow from them. `Engine` (engine.rs) holds one `Core` and one struct per layer. A layer
//! reads the core and never another layer (lib-core-and-layers).

use crate::camera::Camera;
use crate::base::consts::{
    CAMERA_DEPTH, CAMERA_HEIGHT, NEAR_PLANE, SCALE_FAR, SCALE_NEAR, SKY_PARALLAX_STRENGTH,
    VIEW_DISTANCE,
};
use crate::route::sample::sample_between;
use crate::route::track::TrackPoint;

pub struct Core {
    /// Arc-length s along the track (m from start). Equals world Z on a straight, diverges on curves.
    /// `pub`: not a JS type here; Rust-public so `tests/` can drive position.
    pub position: f32,
    /// Wall-clock accumulator (seconds) — the `time`-driver animation clock (scenery-object-animation.v1.3
    /// §6.12 / Design §7a). `update(dt)` adds `dt` AFTER the `paused` guard (pause freezes it), INDEPENDENT
    /// of `velocity` (a standstill-but-playing vehicle still advances it — what lets a time spring finish at
    /// a stop). `seek` does NOT touch it. `pub`: the JS getter is `Engine::time()`;
    /// Rust-public so `tests/` can drive + assert it (the `position` twin).
    pub time: f32,
    /// Forward speed in meters per second.
    velocity: f32,
    /// Viewport aspect ratio (canvasW / canvasH), threaded into every `Camera` via `camera_at` so the
    /// projection's ndc_x is aspect-corrected — no horizontal stretch on a non-square canvas. Set per
    /// frame by the binding (`set_aspect`); default 1.0 (square / the byte-identical baseline). Private:
    /// JS writes it via `set_aspect`, never reads it.
    aspect: f32,
    /// Transport pause flag — when true, `update` holds position (the preview freezes; `seek` still works).
    /// Private: JS toggles it via `set_paused`, never reads it directly.
    paused: bool,
    /// The camera's ride offsets (decisions 25–27, lib-route-camera): `camera_x` metres along the
    /// road's right vector N(s) (＋ right, − left), `camera_y` metres above the route's surface. The
    /// defaults `(0.0, CAMERA_HEIGHT)` are the centreline camera — the byte-identical baseline. Set
    /// per frame by the binding (`set_camera_offset`); `camera_at` builds the eye from them. Private:
    /// JS writes via `set_camera_offset`, never reads them.
    camera_x: f32,
    camera_y: f32,
    /// Precomputed sample table — one TrackPoint every SEGMENT_LENGTH m.
    /// `pub`: not a JS type; Rust-public so `tests/` can read the table.
    pub samples: Vec<TrackPoint>,
}

impl Core {
    /// A core at the start of its route: position 0, time 0, playing, square aspect, the centreline camera.
    pub(crate) fn new(samples: Vec<TrackPoint>, velocity: f32) -> Core {
        Core {
            position: 0.0,
            velocity,
            time: 0.0, // the time-driver clock — advanced by `advance`, never by construction or `seek`
            aspect: 1.0, // no aspect correction until the binding reports the live canvasW/canvasH
            paused: false,
            camera_x: 0.0,           // on the centreline — today's camera
            camera_y: CAMERA_HEIGHT, // at eye height above the surface — today's camera
            samples,
        }
    }

    /// The body of `Engine::track_length`, whose doc states the contract.
    pub(crate) fn track_length(&self) -> f32 {
        self.samples[self.samples.len() - 1].arc_length
    }

    /// The body of `Engine::set_aspect`, whose doc states the contract.
    pub(crate) fn set_aspect(&mut self, aspect: f32) {
        if aspect.is_finite() && aspect > 0.0 {
            self.aspect = aspect;
        }
    }

    pub(crate) fn aspect(&self) -> f32 {
        self.aspect
    }

    /// The body of `Engine::set_camera_offset`, whose doc states the contract.
    pub(crate) fn set_camera_offset(&mut self, x: f32, y: f32) {
        if x.is_finite() && y.is_finite() {
            self.camera_x = x;
            self.camera_y = y;
        }
    }

    pub(crate) fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
    }

    pub(crate) fn is_paused(&self) -> bool {
        self.paused
    }

    /// The body of `Engine::set_velocity`, whose doc states the contract.
    pub(crate) fn set_velocity(&mut self, mps: f32) {
        self.velocity = mps.max(0.0);
    }

    pub(crate) fn velocity(&self) -> f32 {
        self.velocity
    }

    /// One tick of the playhead: the position by the velocity, the clock by `dt`. The pause check is the
    /// caller's (`Engine::update`), because a paused tick also arms no time animation. A `dt` that is
    /// negative or not finite does nothing: the emits index the sample table from `position` and read
    /// `time`, and a NaN in either garbles every later frame (the `set_aspect` fail-soft — a page bug,
    /// not an attack, and the hold is recoverable by any later valid tick).
    pub(crate) fn advance(&mut self, dt: f32) {
        if !dt.is_finite() || dt < 0.0 {
            return; // hold the playhead and the clock
        }
        self.position += self.velocity * dt;
        self.time += dt; // wall-clock — speed-INDEPENDENT, so a standstill (velocity 0) still advances it
    }

    /// Move the playhead to `meters`, clamped to `[0, track_length]`. The clock does not move. A NaN
    /// target keeps the prior position (the `advance` fail-soft; `clamp` does not remove a NaN).
    pub(crate) fn seek(&mut self, meters: f32) {
        let end = self.track_length();
        if meters.is_nan() {
            return;
        }
        self.position = meters.clamp(0.0, end); // time is NOT advanced — scrubbing the distance playhead
    }

    /// Look up the interpolated TrackPoint at arc-length `s` (`Engine::sample` is its public face).
    ///
    /// The sample table is sorted by arc_length but NOT uniformly spaced: a straight segment
    /// contributes a single entry, an arc one per SEGMENT_LENGTH. So it binary-searches the
    /// bracketing pair by arc_length rather than indexing by s / SEGMENT_LENGTH; on a uniform
    /// table this returns the identical pair + fraction as the old O(1) index.
    pub(crate) fn sample(&self, s: f32) -> TrackPoint {
        let s = s.max(0.0);

        // partition_point returns the first index whose arc_length is STRICTLY greater than s — the upper
        // bracket `hi` (clamped into range so s past the track end pins to the last entry via the t clamp in
        // `sample_between`). The lower bracket is hi − 1 (`hi` ≥ 1: samples[0].arc_length == 0 ≤ s). The
        // interpolation itself is the shared `sample_between` seam — the per-frame emit forward cursor
        // (RoadLayer::emit / FieldLayer::emit_span) reaches it
        // WITHOUT this binary search (emit-hotpath-bounds §①).
        let hi = self
            .samples
            .partition_point(|p| p.arc_length <= s)
            .min(self.samples.len() - 1);
        let lo = hi.saturating_sub(1);
        sample_between(&self.samples[lo], &self.samples[hi], s)
    }

    /// Build the per-frame camera at a track point, carrying the engine's viewport `aspect` AND the
    /// camera's ride offsets (`camera_x` along the right vector, `camera_y` above the surface) — the
    /// ONE place both enter the projection, so every pass (road, field, scenery, text, the horizon
    /// probe) sees the identical camera. Bare `Camera::at(p, 0.0, CAMERA_HEIGHT)` stays aspect=1.0
    /// (the test baseline); the live values arrive via `set_aspect` and `set_camera_offset`.
    pub(crate) fn camera_at(&self, point: &TrackPoint) -> Camera {
        Camera::at(point, self.camera_x, self.camera_y).with_aspect(self.aspect)
    }

    /// The visible arc-length window `[w_lo, w_hi]` and the bracketing sample indices `[start, end)`
    /// — the strips BOTH the road (`RoadLayer::emit`) and the field (`FieldLayer::emit`) walk, so they share
    /// identical breakpoints (the field's watertight inner edge depends on it). `w_lo = NEAR_PLANE`
    /// ahead of the player (the camera sits ON the road there, so the surface at the player is at
    /// depth 0 / projects to infinity; one near-plane ahead pins the near edge's cz to NEAR_PLANE,
    /// above the cull threshold — else a merged straight quad culls wholesale → a flash). `w_hi =
    /// w_lo + VIEW_DISTANCE` clamped to the track end. None when the player is past the track end.
    pub(crate) fn visible_window(&self) -> Option<(f32, f32, usize, usize)> {
        let track_end = self.samples[self.samples.len() - 1].arc_length;
        let w_lo = self.position + NEAR_PLANE;
        let w_hi = (w_lo + VIEW_DISTANCE).min(track_end);
        if w_hi <= w_lo {
            return None;
        }
        // start = first sample with arc_length > w_lo; end = first with arc_length ≥ w_hi. On a
        // sparse straight there are 0 interior samples ⇒ one quad spans it (the merge).
        let start = self.samples.partition_point(|p| p.arc_length <= w_lo);
        let end = self.samples.partition_point(|p| p.arc_length < w_hi);
        Some((w_lo, w_hi, start, end))
    }

    /// The body of `Engine::camera_basis`, whose doc states the contract.
    pub(crate) fn camera_basis(&self) -> Vec<f32> {
        let cam = self.camera_at(&self.sample(self.position));
        vec![
            cam.pos.x,
            cam.pos.y,
            cam.pos.z,
            cam.forward.x,
            cam.forward.y,
            cam.forward.z,
        ]
    }

    /// The body of `Engine::camera_depth`, whose doc states the contract.
    pub(crate) fn camera_depth(&self) -> f32 {
        CAMERA_DEPTH
    }

    /// The body of `Engine::depth_bounds`, whose doc states the contract.
    pub(crate) fn depth_bounds(&self) -> Vec<f32> {
        vec![SCALE_NEAR, SCALE_FAR]
    }

    /// The body of `Engine::near_plane`, whose doc states the contract.
    pub(crate) fn near_plane(&self) -> f32 {
        NEAR_PLANE
    }

    /// The body of `Engine::horizon_ndc_y`, whose doc states the contract.
    pub(crate) fn horizon_ndc_y(&self) -> f32 {
        let player = self.sample(self.position);
        let cam = self.camera_at(&player);
        let Some((_, _, start, end)) = self.visible_window() else {
            return 0.0;
        };
        let last = self.samples.len() - 1;
        let mut max_y = f32::NEG_INFINITY;
        for p in &self.samples[start.saturating_sub(1)..=end.min(last)] {
            for corner in [p.center, p.edge(-1.0), p.edge(1.0)] {
                // A corner only defines the VISIBLE horizon if it projects INSIDE the horizontal screen
                // bounds (|ndc_x| ≤ 1). On a sharp bend the per-frame camera `forward` is fixed and does
                // not track the curve, so far down a tight turn the road loops out of the horizontal
                // field of view: its edge corners keep a healthy `cz` (0.25–1.85, verified) yet project
                // to `ndc_x` = 19…150 — far off the SIDE of the screen — while the perspective divide
                // lifts their `ndc_y` to 1…8. Those corners paint ZERO on-screen pixels, but a naive max
                // over all corners takes their inflated `ndc_y` as the horizon, pushing `groundRows` to
                // full height so the renderer skips the sky overpaint and the WHOLE sky reads ground-olive
                // (the s≈1171 bug, verified across the animated sweep 1170.3–1171.1). Gating on ndc_x — the
                // SAME box the GPU clips to — keeps only the road that is actually on screen; with the
                // dense per-sample walk the on-screen corner nearest the ndc_x=±1 edge captures the true
                // silhouette height there. A LEGIT full-screen fill (steep climb) is set by a FAR corner
                // pointing straight ahead (ndc_x ≈ 0, on screen), so this gate leaves it untouched. cz is
                // no longer the discriminator (a bend corner's cz stays healthy while it swings off-side),
                // so the earlier NEAR_PLANE floor is gone — this ONE screen-space gate covers both the
                // off-side loop AND the near-clip spike (that corner's ndc_x is off-screen too).
                if let Some((ndc_x, ndc_y, _)) = cam.project(corner)
                    && ndc_x.abs() <= 1.0
                {
                    max_y = max_y.max(ndc_y);
                }
            }
        }
        if max_y.is_finite() { max_y } else { 0.0 }
    }

    /// The body of `Engine::sky_parallax`, whose doc states the contract.
    pub(crate) fn sky_parallax(&self) -> f32 {
        -self.sample(self.position).tangent_x() * SKY_PARALLAX_STRENGTH
    }
}
