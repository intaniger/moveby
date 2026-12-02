# 9. From a point to a pixel

[↑ All documents](README.md) · [Word list](README.md#the-words-in-these-documents) · [← 8. From WebAssembly to the GPU](08-wasm-to-gpu.md) · [10. Errors →](10-errors.md)

## In short

By default the camera sits 2 m above the road centre at `s = position` and looks along the road.
`set_camera_offset(x, y)` moves its seat to the side and up, but never turns it. A world point
becomes a screen point in five steps: subtract the eye, measure the point along the camera's three
axes, divide by the depth, correct for the canvas shape, and map the depth. The math is
`Camera::project` ([`camera.rs:118-133`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/camera.rs#L118-L133)). The same lines are copied into three vertex shaders. All the
numbers below come from a script that uses the engine's constants.

## The camera

```text
 side view (road flat, y up)                    top view (heading 0, x right)

   eye ●  y = road + 2 m                             ▲ forward (sin θ, 0, cos θ) = (0, 0, 1)
       │╲                                            │
       │  ╲  the ray to a point                       │    ● point (3.25, 0, 10)
       │    ╲                                         │   ╱
  ─────┴──────●────────────────────── road           │  ╱  cx = 3.25 (along right)
       └─ cz ─┘ (distance along forward)        eye  ● ─────────► right (forward.z, 0, −forward.x)
```

- **Eye.** `Camera::at(point, x, y)`: the road centre, plus `x` metres along the road's right vector,
  plus `y` metres up ([`camera.rs:52-74`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/camera.rs#L52-L74)). `Core` holds `x` and `y`. They start at 0 and
  `CAMERA_HEIGHT` = 2 m, and `set_camera_offset` changes them. On `track.bin` at `s = 100`, the camera that `fill_camera()` writes
  gives the eye `(−0.188, 3.202, 99.9998)`: the road is 1.20 m high there. On `home.bin` at `s = 0`,
  `set_camera_offset(1.5, 3)` moves the eye from `(0, 2, 0)` to `(1.5, 3, 0)`. Forward stays `(0, 0, 1)`.
- **The default is exact.** With `x = 0`, `Camera::at` skips the side term instead of adding `right · 0`,
  so the default eye is bit for bit the old one. `lib-route-camera` blessed no golden.
- **Forward.** The road's heading, always flat (`y = 0`). So `cz` does not change with height, and a hill
  moves a point only up or down on the screen. The offsets do not change it (decisions 25–27).
- **Right.** Not stored. It is derived from forward, so it stays at 90° to it.

## Five steps, with one corner

The right edge of the road (half-width 3.25 m), 10 m ahead, on a flat straight. The eye is at `(0, 2, 0)`.
The canvas is 1,600 × 900 (aspect 1.7778).

```text
1  ray    = world − eye            = (3.25, 0, 10) − (0, 2, 0)      = (3.25, −2, 10)
2  cx     = ray · right            = 3.25
   cy     = ray.y                  = −2
   cz     = ray · forward          = 10
3  scale  = CAMERA_DEPTH / cz      = 0.267949 / 10                  = 0.026795
4  ndc_x  = scale · cx / aspect    = 0.026795 × 3.25 / 1.7778       = 0.048984
   ndc_y  = scale · cy             = 0.026795 × −2                  = −0.053590
5  depth  = depth_ndc(scale)                                         = 0.953047

   pixel: x = (0.048984 + 1) / 2 × 1600 = 839.2      y = 900 − (−0.053590 + 1) / 2 × 900 = 474.1
```

The point is a little right of the centre (800) and a little below the middle row (450).

The same five steps in Rust, from [`camera.rs:118-133`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/camera.rs#L118-L133):

```rust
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
```

`w` stays 1 in every vertex shader. So the GPU does no divide of its own, and the shaders send `u·scale`
and `v·scale`. The fragment shader divides them by `scale` again, which gives perspective-correct
texture coordinates ([`lib.rs:29-38`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/lib.rs#L29-L38)).

## What the constants mean

| Constant | Value | What it sets |
|---|---|---|
| `CAMERA_DEPTH` | 1 / tan 75° = 0.267949 | The edge of the screen is where `cy / cz = 3.732`: 75° above the forward line. So 75° is the **half**-angle. The view is 150° high. At 16:9 it is 2 × 81.4° wide |
| `CAMERA_HEIGHT` | 2 m | The eye above the road |
| `NEAR_PLANE` | 0.25 m | The road starts this far ahead of the eye |
| `VIEW_DISTANCE` | 160 m | The road ends this far after `NEAR_PLANE` |
| `CULL_MIN_CZ` | 0.0001 m | Behind this depth a vertex is "behind the camera" |
| `CULL_MAX_CZ` | 160.25 m | No object is drawn farther than this |

The comment at [`base/consts.rs:107-112`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/base/consts.rs#L107-L112) says "FOV = 75°". The math gives 75° from the centre to the edge.
See [13. Known gaps](13-known-gaps.md).

**The bottom of the screen.** `ndc_y = −1` where `cz = 2 × 0.267949 = 0.536 m`. The road starts at
0.25 m, below the screen, so the bottom row always shows road ([`base/consts.rs:77-82`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/base/consts.rs#L77-L82)).

## The depth map

```text
 cz:        0.25         1          10           160.25
 scale:     1.0718       0.2679     0.0268       0.00167
 depth z:   −1.000       0.502      0.953        1.000
            nearest ──────────────────────────► farthest
```

`depth_ndc(scale) = −1 + 2·(SCALE_NEAR − scale)/(SCALE_NEAR − SCALE_FAR)`, clamped to `[−1, 1]`
([`base/consts.rs:139-141`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/base/consts.rs#L139-L141)). It is linear in `scale`, and `scale` is linear across a triangle on the screen,
so the depth is exact at every pixel. Three quarters of the depth range (−1 to 0.502) cover the first
metre, so most of the depth precision is near the camera.

## The horizon row

`horizon_ndc_y()` is the highest `ndc_y` of the road's centre and edges that is on the screen
(`|ndc_x| ≤ 1`), over the samples around the visible window ([`core.rs:182-216`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/core.rs#L182-L216)).

```text
home.bin, s = 0:  the sample at s = 2,635 m is the first one past the window
                  ndc_y = 0.267949 / 2635 × −2 = −0.000203
canvas 900 rows:  horizonRow = round((−0.000203 + 1) / 2 × 900) = 450   (rows from the bottom)
```

[`scene.ts:207-210`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/engine-binding/src/scene.ts#L207-L210) computes this row. The backdrop paints the sky colour above it, and the sky pass
draws the clouds there.

## Where each part of the math runs

| Decision | Runs in | Threshold |
|---|---|---|
| Drop a road or field quad with a corner behind the camera | Rust, `RoadLayer::emit`, `emit_field_trapezoid` | `cz < 0.0001` |
| Drop a scenery card or text glyph too near | Rust, the layer's emit | `cz < 0.25` at any corner |
| Drop an object too far | Rust | `cz > 160.25` |
| Drop a road-frame object that the camera has passed | Rust | rendered `s < position − 10 m` |
| Drop a placed card or label | Rust | the `cz` of its position is outside `[0.25, 160.25]`. A placed entry has no `s`, so no "passed" cull: it still draws past the track's end |
| Sort cards and labels, far first | Rust | by `cz`, road-frame and placed in one order |
| Project road, field and scenery vertices | GLSL `project()` | `step(0.0001, cz)` or `step(u_nearPlane, cz)` as a safety net |
| Project text vertices | Rust, `projects!` in `emit_label` | `cz < 0.0001` |

The CPU decides about whole quads, because one GLSL vertex cannot see the other three corners of its quad
([`layers/road.rs:49-59`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/layers/road.rs#L49-L59)).

Sources: `camera.rs`, `base/consts.rs`, `core.rs`, the vertex shaders; a script that uses those constants
(`CAMERA_DEPTH = 1/3.732051`); `Camera::project`, `horizon_ndc_y()` and the camera (then `camera_basis()`, now `fill_camera()`) from a scratch test
that loads both fixtures at `1dc9e10`.
