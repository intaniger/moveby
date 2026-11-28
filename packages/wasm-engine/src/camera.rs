use crate::base::consts::{CAMERA_DEPTH, CAMERA_HEIGHT, CULL_MIN_CZ};
use crate::route::track::TrackPoint;
use crate::base::vec::Vec3;

/// Project inputs through `$cam.project(..)`; yields `Some((p1, p2, …))` if every
/// projection succeeds, else `None`. The input list may be parenthesized or flat.
///
///   let Some((a, b)) = projects!(cam, in_a, in_b)   else { continue };
///   let Some((a, b)) = projects!(cam, (in_a, in_b)) else { continue };
#[macro_export]
macro_rules! projects {
    // parenthesized list → strip the parens, re-dispatch to the flat arm
    ( $cam:expr, ( $($input:expr),+ $(,)? ) ) => {
        $crate::projects!($cam, $($input),+)
    };
    // flat list
    ( $cam:expr, $($input:expr),+ $(,)? ) => {
        (|| Some(( $( $cam.project($input)? ),+ )))()
    };
}

// ── Camera ────────────────────────────────────────────────────────────────────
//
// The camera is where it sits (pos) and where it looks (forward, a unit vector). `right` and world-`up`
// are derived on demand, not stored — all three are orthonormal (length 1, 90° apart).
//
// At heading θ=0 (straight road):
//   forward = (0, 0, 1)  — along +Z
//   right   = (1, 0, 0)  — along +X
//   up      = (0, 1, 0)  — up
//
// At any other heading, forward and right rotate with the road; up stays (0, 1, 0) for a flat road.

pub struct Camera {
    pub pos: Vec3,     // world-space eye position
    pub forward: Vec3, // unit look direction
    /// Viewport aspect ratio (canvasW / canvasH). `project` divides ndc_x by it so a non-square viewport
    /// does not stretch the scene horizontally (Foundations §1 NDC→screen / §2 the focal's aspect term).
    /// 1.0 = no correction — the test default and the byte-identical baseline; the engine sets the live
    /// value via `set_aspect` → `camera_at`.
    pub aspect: f32,
}

impl Camera {
    /// Build the camera for the current frame. Two PoC constraints (see .claude/tasks/curved-road.md):
    /// it sits on the road centreline (lateral = 0) and looks exactly along the tangent (no lookahead).
    pub fn at(point: &TrackPoint) -> Camera {
        Camera {
            pos: Vec3 {
                x: point.center.x,
                y: point.center.y + CAMERA_HEIGHT, // ride the road: elevation + eye height
                z: point.center.z,
            },
            // Tangent (sin θ, cos θ) lifted into XYZ — forward stays in the XZ plane.
            // forward.y = 0 is LOAD-BEARING: cz = ray·forward then annihilates y, so depth is
            // independent of elevation (hills.md §3; the cz⊥y test guards exactly this).
            forward: Vec3 {
                x: point.tangent_x(),
                y: 0.0,
                z: point.tangent_z(),
            },
            aspect: 1.0, // default: no aspect correction (square viewport); Engine::camera_at overrides it
        }
    }

    /// Set the viewport aspect (canvasW / canvasH) for this camera — `Camera::at(p).with_aspect(a)`.
    /// Keeps `at`'s signature unchanged (so direct `Camera::at` callers — incl. `tests/` — stay at the
    /// 1.0 baseline) while letting the engine thread the live aspect in at the construction sites.
    pub fn with_aspect(mut self, aspect: f32) -> Self {
        self.aspect = aspect;
        self
    }

    /// Right vector, derived from forward (= up × forward) — `(forward.z, 0, −forward.x)`. Not stored;
    /// orthonormal to forward by construction. The y-term is 0 for any forward.y, so it holds under hills
    /// too (assumes no banking). `pub`: `project()` is the internal caller, AND the camera-anchored text
    /// builds its billboard on this basis (engine-text.v1 §4 — the ONLY consumer outside `project`).
    pub fn right(&self) -> Vec3 {
        Vec3 {
            x: self.forward.z,
            y: 0.0,
            z: -self.forward.x,
        }
    }

    /// Just the camera-relative depth `cz = dot(ray, forward)` — no cull, no scale, no NDC. project-in-
    /// shader (field/scenery/text): several cz-dependent DECISIONS (the far-cull threshold, the
    /// back-to-front sort key, the field's outward λ-extension) must still run on the CPU even after the
    /// FINAL per-vertex projection moves to GLSL — those decisions need only `cz`, not a full projection,
    /// so they use this narrower helper instead of `project()`. `pub` — the emit fns above call it
    /// (`&self`, private-module-internal in effect) and the `tests/` cargo-test seam re-derives NDC via
    /// `project()`, never this.
    pub fn depth(&self, world: Vec3) -> f32 {
        world.sub(self.pos).dot(self.forward)
    }

    /// Project a world-space point into NDC, returning (ndc_x, ndc_y, scale).
    ///
    /// Steps:
    ///   1. ray = world − self.pos             (vector from camera to point)
    ///   2. cx  = dot(ray, right)              (how far to camera's right)
    ///   3. cy  = ray.y                        (height above camera; ≡ dot(ray, world-up))
    ///   4. cz  = dot(ray, forward)            (true depth along look direction)
    ///   5. scale = CAMERA_DEPTH / cz          (perspective scale; large = close)
    ///   6. ndc_x = scale × cx / aspect,  ndc_y = scale × cy   (aspect divides x ONLY — the §1/§2 term)
    ///
    /// Returns None when cz < CULL_MIN_CZ (behind or at camera).
    pub fn project(&self, world: Vec3) -> Option<(f32, f32, f32)> {
        let ray = world.sub(self.pos);
        let cx = ray.dot(self.right());
        let cy = ray.y; // = dot(ray, world-up (0,1,0)); up is a constant, not stored
        let cz = ray.dot(self.forward);
        // Cull only geometry at or behind the camera. A small positive cz (very close) gives a large
        // scale, but the GPU clips anything outside NDC [-1,1], so large-scale vertices are safe.
        if cz < CULL_MIN_CZ {
            return None;
        }
        let scale = CAMERA_DEPTH / cz;
        // Aspect term: ndc_x shrinks by aspect (canvasW/canvasH) so a landscape viewport doesn't stretch
        // the scene horizontally. ndc_y and the depth `scale` are aspect-independent; aspect=1.0 ⇒ no-op
        // (byte-identical baseline). Foundations §1 (NDC→screen) / §2 (the focal's aspect complement).
        Some((scale * cx / self.aspect, scale * cy, scale))
    }
}
