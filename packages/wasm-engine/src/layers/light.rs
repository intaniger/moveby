//! `struct LightLayer` and its whole `impl`: the light of a frame — the ambient colour and the sky colour
//! the scene writes, and the scene's lights as the fragment shader reads them. The maths runs there
//! (`light.glsl`): a straight road is one quad, so no vertex stands near a lamp. It reads the core and no
//! other layer (lib-core-and-layers).
//!
//!   value block   [ambient rgb][sky rgb][light record 11 × L]          L = the scene's lights
//!   uniforms      [ambient rgb, 1][sky rgb, 1][place 4·L][colour 4·L][aim 4·L]
//!   glow          one quad per light with a halo in view

use crate::base::consts::{CAMERA_DEPTH, GLOW_FLOATS_PER_VERTEX, LIGHT_UNIFORM_MAX, NEAR_PLANE};
use crate::base::vec::Vec3;
use crate::camera::Camera;
use crate::core::Core;
use crate::macros::push_quad4;
use std::f32::consts as math;

/// The slots of this layer's slice ahead of the light records: the ambient colour, then the sky colour,
/// each `rgb` (light-sources.md, "The properties").
pub const LIGHT_FIELD_SLOTS: usize = 6;
/// The values of one light's record, in the scene's property order: `x, y, z, radius, color_r, color_g,
/// color_b, glow`, then a beam's `yaw, pitch, cone`. A lamp's last three hold 0: no leaf feeds them.
pub const LIGHT_RECORD_SLOTS: usize = 11;
/// The head of the frame's uniforms, as the fragment shaders declare it: `[ambient rgb, 1]`, then
/// `[sky rgb, 1]` — two `vec4`.
const HEAD_FLOATS: usize = 8;
const FLOATS_PER_VEC4: usize = 4;
/// Where a light's radius, its colour parts and its glow sit in its record.
const RADIUS: usize = 3;
const COLOR: std::ops::Range<usize> = 4..7;
const GLOW: usize = 7;
const CONE: usize = 10;
/// The part of a beam's `cone` that has full brightness: from here to the cone's edge it fades to 0.
const FULL_CONE: f32 = 0.8;

/// The light records of a block's slice, one slice per light.
fn records(values: &[f32]) -> std::slice::ChunksExact<'_, f32> {
    values[LIGHT_FIELD_SLOTS..].chunks_exact(LIGHT_RECORD_SLOTS)
}

/// One light's record in a block's slice.
fn record(values: &[f32], index: usize) -> &[f32] {
    &values[LIGHT_FIELD_SLOTS + index * LIGHT_RECORD_SLOTS..][..LIGHT_RECORD_SLOTS]
}

/// Whether a light's sphere touches what the camera can show. `place` is its centre in camera space.
///
/// ```text
///   top view            \   shown   /      the window: NEAR_PLANE to `far` ahead of the eye
///                        \         /       the side:   |x| · CAMERA_DEPTH = z · aspect
///     lamp (  ) outside   \       /        the top:    |y| · CAMERA_DEPTH = z
///                          \ eye /
/// ```
///
/// The four edges matter where a road turns back: a lamp beside another leg of it can be nearer in depth
/// than the lamps in view, and would take their slots. `outside` is the distance from the centre to an
/// edge's plane, positive off the screen. Every test is false for a NaN, so a place too far for a float
/// is never sent.
fn sphere_touches_view(place: Vec3, radius: f32, aspect: f32, far: f32) -> bool {
    let outside = |across: f32, half: f32| {
        let normal = (CAMERA_DEPTH * CAMERA_DEPTH + half * half).sqrt();
        (across.abs() * CAMERA_DEPTH - place.z * half) / normal
    };
    place.z + radius >= NEAR_PLANE
        && place.z - radius <= far
        && outside(place.x, aspect) <= radius
        && outside(place.y, 1.0) <= radius
}

/// A beam's aim as a unit vector in world space. It turns as an image turns: `yaw = 0` aims along `+Z`,
/// `yaw = π/2` along `+X`, and a positive `pitch` aims down.
fn beam_aim(yaw: f32, pitch: f32) -> Vec3 {
    Vec3 {
        x: yaw.sin() * pitch.cos(),
        y: -pitch.sin(),
        z: yaw.cos() * pitch.cos(),
    }
}

/// The edge of a beam as the shader reads it, `edge = clamp(cos θ · k + m, 0, 1)`, with θ the angle from
/// the aim: 1 inside `FULL_CONE` of the cone, 0 outside the cone (RTR 4e Eq. 5.18, p. 115).
///
/// ```text
///   k = 1 / (cos(0.8 · cone) − cos cone)      m = −cos cone · k
///   cone = π/2:  k = 1 / (0.309 − 0) = 3.24,  m = 0   →  θ = 0: edge 1,   θ = π/2: edge 0
/// ```
fn cone_edge(cone: f32) -> [f32; 2] {
    let outer = cone.cos();
    let inner = (FULL_CONE * cone).cos();
    let k = (1.0 / (inner - outer)).min(LIGHT_UNIFORM_MAX);
    [k, -outer * k]
}

pub struct LightLayer {
    /// One per light, in the scene's order: `true` for a beam, `false` for a lamp.
    beams: Vec<bool>,
    /// The frame's light uniforms, for JavaScript to read through views over it (`Engine::lights_ptr`,
    /// the `camera_ptr` form). Engine-owned scratch: a frame makes no `Vec` for the light. `pub`: not a
    /// JS type; Rust-public so `tests/` can read what `fill_lights` wrote.
    pub uniforms: Vec<f32>,
    /// The lights of the frame that can reach the view, nearest first: each one's camera depth and its
    /// place among the lights. Sized once for every light, then cleared and refilled: a frame allocates
    /// nothing.
    order: Vec<(f32, usize)>,
    /// The frame's glow quads (`emit_glow`), reused: sized once for every light, so it never reallocates.
    pub(crate) glow_vbuf: Vec<f32>,
    /// The floats of one glow quad for every light.
    pub(crate) max_glow_floats: usize,
}

impl LightLayer {
    /// A layer over a scene's lights. The head starts at full light; a light's slot with no light in it
    /// holds zeros, which add nothing in the shader.
    pub(crate) fn new(beams: Vec<bool>) -> LightLayer {
        let mut uniforms = vec![0.0; HEAD_FLOATS + 3 * FLOATS_PER_VEC4 * beams.len()];
        let order = Vec::with_capacity(beams.len());
        let max_glow_floats = beams.len() * 4 * GLOW_FLOATS_PER_VERTEX;
        uniforms[..HEAD_FLOATS].fill(1.0);
        LightLayer {
            beams,
            uniforms,
            order,
            glow_vbuf: Vec::with_capacity(max_glow_floats),
            max_glow_floats,
        }
    }

    /// How many lights the scene declares.
    pub(crate) fn light_count(&self) -> usize {
        self.beams.len()
    }

    /// This layer's slice length in the frame's value block.
    pub(crate) fn value_len(&self) -> usize {
        LIGHT_FIELD_SLOTS + self.beams.len() * LIGHT_RECORD_SLOTS
    }

    /// The start values of this layer's slice in a block that was just sized: ambient 1 and sky 1, the
    /// full light. Without them a `draw()` before the scene's first commit would be black.
    pub(crate) fn start(&self, values: &mut [f32]) {
        values[..LIGHT_FIELD_SLOTS].fill(1.0);
    }

    /// Validate this layer's slice of a would-be value block: the six colour parts each finite and in
    /// 0..=1; then each light's record, every value finite, its `radius` and `glow` not below 0, its
    /// colour parts in 0..=1, its `cone` in 0..=π (decision 60: a value out of range is refused, never
    /// clamped). A `radius` of 0 and a `glow` of 0 are LEGAL: the first lights nothing, the second shows no halo. Returns the
    /// first bad value's index in the BLOCK (`base` plus the offset into this slice). Pure: the entry
    /// validates before it copies, all-or-nothing.
    pub(crate) fn check_values(&self, values: &[f32], base: usize) -> Result<(), usize> {
        debug_assert_eq!(values.len(), self.value_len());
        for (offset, part) in values[..LIGHT_FIELD_SLOTS].iter().enumerate() {
            if !part.is_finite() || !(0.0..=1.0).contains(part) {
                return Err(base + offset);
            }
        }
        for (index, record) in records(values).enumerate() {
            let at = base + LIGHT_FIELD_SLOTS + index * LIGHT_RECORD_SLOTS;
            for (offset, value) in record.iter().enumerate() {
                let out_of_range = !value.is_finite()
                    || ((offset == RADIUS || offset == GLOW) && *value < 0.0)
                    || (COLOR.contains(&offset) && !(0.0..=1.0).contains(value))
                    || (offset == CONE && !(0.0..=math::PI).contains(value));
                if out_of_range {
                    return Err(at + offset);
                }
            }
        }
        Ok(())
    }

    /// Write the frame's uniforms from this layer's slice of the live block: the two colours, then the
    /// lights that can reach the view, nearest first. The shader loops over the first N of them.
    pub(crate) fn fill(&mut self, core: &Core, values: &[f32]) {
        self.uniforms[..HEAD_FLOATS].copy_from_slice(&[
            values[0], values[1], values[2], 1.0, values[3], values[4], values[5], 1.0,
        ]);
        // A slot with no light holds zeros: the shader adds nothing for it.
        self.uniforms[HEAD_FLOATS..].fill(0.0);
        let cam = core.camera_at(&core.sample(core.position));
        self.keep_reachable(core, values, &cam);
        for slot in 0..self.order.len() {
            let index = self.order[slot].1;
            self.write_light(slot, self.beams[index], record(values, index), &cam);
        }
    }

    /// Keep the lights that reach the view this frame (`sphere_touches_view`), nearest first; lights at one
    /// depth keep the scene's order. Each goes straight to its place: the library's sorts would add 11 KB
    /// to the `.wasm` for a list of a few lights. A light with a radius of 0
    /// lights nothing, so it never enters: its `1 / radius` would be infinite, and the pixel at its place
    /// NaN. Nor does a beam with a cone of 0.
    fn keep_reachable(&mut self, core: &Core, values: &[f32], cam: &Camera) {
        self.order.clear();
        for (index, record) in records(values).enumerate() {
            let [x, y, z, radius, ..] = *record else {
                unreachable!("a light record is exactly {LIGHT_RECORD_SLOTS} f32");
            };
            if radius == 0.0 || (self.beams[index] && record[CONE] == 0.0) {
                continue;
            }
            let place = cam.view_place(Vec3 { x, y, z });
            if sphere_touches_view(place, radius, cam.aspect, core.view_distance.cull_max_cz()) {
                let at = self.order.partition_point(|kept| kept.0 <= place.z);
                self.order.insert(at, (place.z, index));
            }
        }
    }

    /// Write one kept light into slot `slot` of the three arrays: its place, its colour and its aim, each
    /// one `vec4`, all in camera space (metres right, up and ahead of the eye).
    fn write_light(&mut self, slot: usize, beam: bool, record: &[f32], cam: &Camera) {
        let [x, y, z, radius, color_r, color_g, color_b, _, yaw, pitch, cone] = *record else {
            unreachable!("a light record is exactly {LIGHT_RECORD_SLOTS} f32");
        };
        let count = self.beams.len();
        let at = |array: usize| HEAD_FLOATS + FLOATS_PER_VEC4 * (array * count + slot);
        let place = cam.view_place(Vec3 { x, y, z });
        // A lamp shines in all directions: `edge` is 1 for every pixel, whatever its aim.
        let (aim, [k, m]) = if beam {
            (cam.view_direction(beam_aim(yaw, pitch)), cone_edge(cone))
        } else {
            (Vec3 { x: 0.0, y: 0.0, z: 1.0 }, [0.0, 1.0])
        };
        self.uniforms[at(0)..at(0) + FLOATS_PER_VEC4].copy_from_slice(&[
            place.x,
            place.y,
            place.z,
            // In units of the radius. Capped, so no device reads an infinite uniform: a radius under
            // 0.12 mm reaches 0.12 mm (`LIGHT_UNIFORM_MAX`).
            (1.0 / radius).min(LIGHT_UNIFORM_MAX),
        ]);
        self.uniforms[at(1)..at(1) + FLOATS_PER_VEC4]
            .copy_from_slice(&[color_r, color_g, color_b, k]);
        self.uniforms[at(2)..at(2) + FLOATS_PER_VEC4]
            .copy_from_slice(&[aim.x, aim.y, aim.z, m]);
    }

    /// Emit the visible halo of each light: a quad that faces the camera, `glow` metres from its middle to
    /// each side. `maxLights` does not limit it. The quads keep the scene's order: they ADD their colour,
    /// and a sum has no order.
    ///
    /// The brightness is `depth / glow`, at most 1: it falls to 0 as the camera comes nearer to the lamp
    /// than the halo's own radius, so the camera passes a lamp with no white flash.
    pub(crate) fn emit_glow(&self, core: &Core, values: &[f32], buf: &mut Vec<f32>) {
        let cam = core.camera_at(&core.sample(core.position));
        let far = core.view_distance.cull_max_cz();
        for record in records(values) {
            let [x, y, z, _, color_r, color_g, color_b, glow, ..] = *record else {
                unreachable!("a light record is exactly {LIGHT_RECORD_SLOTS} f32");
            };
            let place = cam.view_place(Vec3 { x, y, z });
            // The depth test keeps the division safe. A halo lies inside the sphere of its own radius.
            let shown = glow > 0.0
                && (NEAR_PLANE..=far).contains(&place.z)
                && sphere_touches_view(place, glow, cam.aspect, far);
            if !shown {
                continue;
            }
            let scale = CAMERA_DEPTH / place.z;
            let brightness = (place.z / glow).min(1.0);
            let corner = |side_x: f32, side_y: f32| {
                [
                    scale * (place.x + side_x * glow) / cam.aspect,
                    scale * (place.y + side_y * glow),
                    scale,
                    side_x,
                    side_y,
                    color_r * brightness,
                    color_g * brightness,
                    color_b * brightness,
                ]
            };
            push_quad4!(
                buf,
                &corner(-1.0, -1.0),
                &corner(1.0, -1.0),
                &corner(1.0, 1.0),
                &corner(-1.0, 1.0),
            );
        }
    }
}
