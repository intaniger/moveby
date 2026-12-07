use crate::base::consts::{CAMERA_DEPTH, CULL_MIN_CZ};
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
    /// Build the camera for the current frame from the sample it rides. The camera is a road-relative
    /// vehicle again (Foundations §4): its state is `(s, x, y)` — the caller picks the sample `s`, this
    /// fn offsets the eye `x` metres along the road's right vector N(s) and lifts it `y` metres above
    /// the surface, and aims it along the tangent T(s) (decisions 25–27: the heading is the ROAD's,
    /// never dynamic per state). `x = 0, y = CAMERA_HEIGHT` is the historic centreline camera, bit for
    /// bit — which is why `x = 0.0` skips the side term: adding `N·0.0` could flip a zero's sign
    /// (feedback_prefer_the_form_that_touches_the_value_least).
    pub fn at(point: &TrackPoint, x: f32, y: f32) -> Camera {
        let (mut eye_x, mut eye_z) = (point.center.x, point.center.z);
        if x != 0.0 {
            eye_x += point.right_x() * x;
            eye_z += point.right_z() * x;
        }
        Camera {
            pos: Vec3 {
                x: eye_x,
                y: point.center.y + y, // ride the road: surface elevation + the height offset
                z: eye_z,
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

    /// Set the viewport aspect (canvasW / canvasH) for this camera —
    /// `Camera::at(p, 0.0, CAMERA_HEIGHT).with_aspect(a)`. Lets the engine thread the live aspect in
    /// at the construction sites while a bare `tests/` call keeps the 1.0 baseline (no correction).
    pub fn with_aspect(mut self, aspect: f32) -> Self {
        self.aspect = aspect;
        self
    }

    /// Right vector, derived from forward (= up × forward) — `(forward.z, 0, −forward.x)`. Not stored;
    /// orthonormal to forward by construction. The y-term is 0 for any forward.y, so it holds under hills
    /// too (assumes no banking). `pub`: `project()` is the internal caller (and the GLSL mirrors of it);
    /// `tests/` may read it too.
    pub fn right(&self) -> Vec3 {
        Vec3 {
            x: self.forward.z,
            y: 0.0,
            z: -self.forward.x,
        }
    }

    /// Just the camera-relative depth `cz = dot(ray, forward)` — no cull, no scale, no NDC. project-in-
    /// shader (road/field/scenery): several cz-dependent DECISIONS (the far-cull threshold, the
    /// back-to-front sort key, the field's outward λ-extension, the per-corner near-clip gates) must
    /// still run on the CPU even after the FINAL per-vertex projection moves to GLSL — those decisions
    /// need only `cz`, not a full projection, so they use this narrower helper instead of `project()`.
    /// `pub` — the layer emits call it, and the `tests/` cargo-test seam re-derives NDC via
    /// `project()`, never this.
    pub fn depth(&self, world: Vec3) -> f32 {
        world.sub(self.pos).dot(self.forward)
    }

    /// A world point in camera space: metres right of the eye (`x`), up (`y`) and ahead (`z`). What
    /// `project` divides by the depth; the light reads it undivided (layers/light.rs).
    pub(crate) fn view_place(&self, world: Vec3) -> Vec3 {
        self.view_direction(world.sub(self.pos))
    }

    /// A world direction in camera space: its parts along the camera's right, up and forward.
    pub(crate) fn view_direction(&self, world: Vec3) -> Vec3 {
        Vec3 {
            x: world.dot(self.right()),
            y: world.y,
            z: world.dot(self.forward),
        }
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
