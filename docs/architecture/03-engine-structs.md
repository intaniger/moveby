# 3. The engine: structs and methods

[↑ All documents](README.md) · [Word list](README.md#the-words-in-these-documents) · [← 2. The engine: modules](02-engine-modules.md) · [4. The binding →](04-binding.md)

## In short

Seven structs do the engine's work. `Engine` is the only one that JavaScript sees. It holds one `Core`,
one struct for each layer and the frame's value block, and it forwards each JS call to one of them. `Core`
holds the route, the playhead and the camera's seat. `Camera` turns a world point into a screen point.
Each layer struct writes its own vertices for one frame. The values below come from
`tests/fixtures/home.bin` and `track.bin`.

## `Engine` — the façade (`engine.rs`, 537 lines)

- **Problem it solves.** JavaScript needs one object with plain methods. The engine's real state is
  split across a core and up to four layers.
- **A comparison.** A hotel front desk. A guest talks to one desk, and the desk calls the right room.
- **Holds.** `core: Core`, `road: RoadLayer`, `field: Option<FieldLayer>`, `scenery:
  Option<SceneryLayer>`, `text: Option<TextLayer>`, `values: Vec<f32>` ([`engine.rs:36-61`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/engine.rs#L36-L61)). The
  fields are `#[wasm_bindgen(skip)] pub`: JS cannot see them, but `tests/` can.

The 28 JS methods of the lean flavor, by job (the studio flavor adds `new`; `free` is not counted):

| Job | Methods | in → out, with a real value |
|---|---|---|
| Build | `from_config_bytes(bytes)`; `new(config)` on the studio flavor | 343 B of `home.bin` → an `Engine`, or an `Error` whose message is a code |
| Describe the track | `layers()`, `track_length()` | `home.bin` → `[1, 2, 3, 4]` and 2,699.17 m |
| Move | `seek(m)`, `update(dt)`, `position()`, `time()` | `seek(100)` → `position()` = 100. `update(0.5)` → `time()` 0 → 0.5, `position()` stays 0 |
| Viewport | `set_aspect(a)`, `aspect()` | `set_aspect(16/9)`. A value ≤ 0 or not finite is ignored |
| Camera seat | `set_camera_offset(x, y)` | home at `s = 0`, `set_camera_offset(1.5, 3)` → the eye moves from `(0, 2, 0)` to `(1.5, 3, 0)`. A value that is not finite is ignored |
| Camera uniforms | `fill_camera()` with `camera_ptr()`, `camera_depth()`, `depth_bounds()`, `near_plane()`, `dash_anchor()` | home at `s = 0`: the camera `fill_camera()` writes = `[0, 2, 0, 0, 0, 1]` (eye, then forward) |
| Backdrop and sky | `horizon_ndc_y()`, `sky_parallax()` | home at `s = 0`: −0.000203 |
| Store sizes | `max_draw_bytes()`, `max_field_draw_bytes()`, `max_scenery_draw_bytes()`, `max_text_draw_bytes()` | home: 12,288 · 10,560 · 1,280 · 0 bytes |
| Emit, one layer | `fill_and_view()`, `fill_field_and_view()`, `fill_scenery_and_view()`, `fill_text_and_view()` | home at `s = 0`: views of 48 · 40 · 300 · 0 floats |
| Draw ranges | `field_draw_ranges()`, `field_atlas_draw_ranges()`, `text_draw_ranges()` | home at `s = 0`, atlas ranges: `[0.00098, 0.00098, 0.49902, 0.49902, 0, 8]` |

`layers()` answers from the engine's own state, not from the file. A track built from a JS object answers the same way. From [`engine.rs:199-213`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/engine.rs#L199-L213):

```rust
pub fn layers(&self) -> Vec<u8> {
    let optional = [
        (SectionTag::Lanes, self.road.declares_lanes),
        (SectionTag::Field, self.field.is_some()),
        (SectionTag::Scenery, self.scenery.is_some()),
        (SectionTag::Text, self.text.is_some()),
    ];
    let declared = optional
        .into_iter()
        .filter_map(|(tag, declared)| declared.then_some(tag));
    std::iter::once(SectionTag::Route)
        .chain(declared)
        .map(|tag| tag as u8)
        .collect()
}
```

- **`from_parts`** (Rust only, [`engine.rs:384-442`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/engine.rs#L384-L442)) is the one build path. Both constructors call it.
  It runs every check in a fixed order and returns only a whole engine.
- **The store methods are generated.** `zero_copy_pass!` writes the size, fill and refill methods of
  each layer ([`engine.rs:63-107`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/engine.rs#L63-L107)). An absent layer gives size 0 and an empty view.
- **Limit.** Each layer adds methods to this one struct. [12. How to add a layer](12-adding-a-layer.md)
  counts them.

### The value block

`lib-world-objects` added **placed** objects and labels. A placed object has no `s` and no lateral. Its
position, rotation and size come each frame from the scene, in one flat array: the value block.

```text
 values = [ camera x, camera y │ asset 0: w, h │ … │ placed 0: x, y, z, yaw, pitch, roll, scale │ … │ label 0: x, y, z, yaw, height, alpha │ … ]
            2 slots             2 per asset          7 per placed object                            6 per placed label
            └ VALUES_CAMERA_SLOTS              └──────────── scenery's slice ─────────────┘     └──── text's slice ────┘
```

- **The record's angles are radians** (decision 115): a placed object's `yaw`, `pitch` and `roll`, and
  a placed label's `yaw`. A card at +π/2 faces +X. The road-frame object's `rotationDeg`, `pitchDeg`
  and `rollDeg` keep their degrees; the road path converts at its call site.

- **Sized once.** `install_layers` sizes it from the declared layers ([`engine.rs:448-459`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/engine.rs#L448-L459)). Both fixtures
  declare no placed data, so their block is 2 long. An engine with one asset and one placed object has a
  block of 11.
- **Written all or nothing.** `set_value_block(values)` checks the length and every value first. A bad
  block writes nothing, and the error is the index of the first bad value ([`engine.rs:500-529`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/engine.rs#L500-L529)). Example:
  an asset height of −1 at index 3 gives `Err(3)`.
- **Read by the emit.** The third arm of `zero_copy_pass!` hands scenery and text their slices.
- **Limit.** `set_value_block` is Rust only: no `#[wasm_bindgen]` method writes the block. So a page
  cannot move a placed object yet, and the block stays all zeros. A size, a `scale` or a `height` of 0
  hides the card, so a placed object from a track file draws nothing in a page today. The two camera slots
  are checked, but no code reads them: the camera seat comes from `set_camera_offset`.

## `Core` — the route, the playhead and the seat (`core.rs`, 222 lines)

- **Problem it solves.** Every layer needs the same facts for this frame: where the camera is, which part
  of the route is visible, and the time.
- **A comparison.** The playhead of a video editor, plus the film it moves over.
- **Holds.** `samples: Vec<TrackPoint>`, `position`, `time`, `aspect`, `camera_x`, `camera_y`.

| Method | in → out |
|---|---|
| `sample(s)` | `s` → the `TrackPoint` at `s`, interpolated between the two samples around it (binary search) |
| `visible_window()` | → `(w_lo, w_hi, start, end)`. Home at `position = 0`: `(0.25, 160.25, 1, 1)`: no sample inside, so one quad |
| `camera_at(point)` | a `TrackPoint` → a `Camera` with the live aspect and the two offsets. The one place where both enter |
| `horizon_ndc_y()` | → the highest on-screen `ndc_y` of the road's centre and edges near the window |
| `sky_parallax()` | → `−sin(heading) · 0.25`: the cloud shift on a bend |
| `advance(dt)` | `time += dt`. A `dt` that is negative or not finite does nothing |
| `seek(m)` | `position = m`, clamped to `[0, track_length]`. A NaN does nothing. `time` does not move |
| `set_camera_offset(x, y)` | the two offsets. A value that is not finite does nothing |

- **Limit.** `position`, `time` and `samples` are `pub`. The layers read them as fields, not through
  methods.

## `Camera` — from a world point to the screen (`camera.rs`, 134 lines)

- **Problem it solves.** A world point must become a screen point and a depth.
- **Holds.** `pos` (the eye), `forward` (the road's heading, `y = 0`), `aspect`.

| Method | in → out |
|---|---|
| `at(point, x, y)` | a `TrackPoint` → eye `center + right·x + (0, y, 0)`, forward `(sin θ, 0, cos θ)`. With `x = 0` it skips the side term, so the default camera is bit for bit the old one |
| `depth(world)` | a point → `cz`, its distance along `forward` |
| `project(world)` | a point → `(ndc_x, ndc_y, scale)`, or `None` when `cz < 0.0001` |
| `right()` | → `(forward.z, 0, −forward.x)`. Derived, never stored |

The math, with numbers, is in [9. From a point to a pixel](09-point-to-pixel.md).

## The four layer structs

Each layer struct has the same shape: a constructor that checks and sizes, an `emit(&self, core, …)`
that writes this frame, a `vbuf` store and its `max_floats`. Each reads `Core` and no other layer. The
scenery and text emits also get their slice of the value block.

| Struct | Problem it solves | Holds | `emit` writes |
|---|---|---|---|
| `RoadLayer` (`layers/road.rs`) | Draw the road surface and its lane lines | `vbuf`, `max_floats`, `declares_lanes` | One quad per strip of the visible window, 4 records of 12 floats |
| `FieldLayer` (`layers/field.rs`) | Draw textured ground beside the road | `spans`, `atlas`, `ranges`, `atlas_ranges`, `vbuf`, `max_floats` | Per side, one trapezoid per strip that a span covers, with 4 records of 5 floats |
| `SceneryLayer` (`layers/scenery.rs`) | Draw billboards that can spring, wobble or follow an equation, and placed cards | `config` (objects, sprites, assets, placed), `triggers`, `sprite_index`, `max_s_displacement`, `vbuf`, `max_floats` | One card per visible object, road-frame and placed in one far-to-near order, with 4 records of 5 floats |
| `TextLayer` (`layers/text.rs`) | Draw labels from a glyph sheet, on the road or placed | the laid-out road labels and placed labels, `ranges`, `max_s_displacement`, `vbuf`, `max_floats` | One quad per glyph, far to near, with 4 records of 5 floats, already projected |

Real output, at `s = 0`, aspect 16:9:

| Struct | `home.bin` | `track.bin` |
|---|---|---|
| `RoadLayer` | 1 quad (48 floats); store 64 quads | 321 quads (15,408 floats); store 327 quads |
| `FieldLayer` | 2 trapezoids (40 floats), one atlas bucket | 642 trapezoids (12,840 floats) |
| `SceneryLayer` | 15 of 16 cards (300 floats) | 4 cards (80 floats) |
| `TextLayer` | absent | 8 glyph quads (160 floats), 1 label range |

Points to know about each struct:

- **`RoadLayer`.** It is the only layer struct that every engine has, because every track has a route.
  It drops a whole quad when any corner has `cz < 0.0001` ([`layers/road.rs:119-125`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/layers/road.rs#L119-L125)). The shader
  cannot do this: one vertex does not see its quad's other corners.
- **`FieldLayer`.** It reuses the road's window and the road's own edge corners, so the ground meets the
  road with no gap. It writes "file" spans first, grouped by `texture_id`, then one bucket for each
  atlas-cell span ([`layers/field.rs:103-166`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/layers/field.rs#L103-L166)). A track file can carry only atlas-cell spans.
- **`SceneryLayer`.** It is the only layer with state that changes between frames: `triggers`, the arm
  time of each time-driven spring. `Engine::update` calls `arm`, and `Engine::seek` calls `reconcile`
  ([`engine.rs:226-250`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/engine.rs#L226-L250)). Its emit sorts road-frame and placed cards by `cz` together, far first, so the alpha
  blend comes out right ([`layers/scenery.rs:390`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/layers/scenery.rs#L390)). A placed card turns about the world axes (`Basis::WORLD`). A
  road-frame card turns about the road at its `s`. Both go through one tail, `emit_card`. **Its store
  counts the road-frame objects only, not the placed ones.** See gap 1 on [13](13-known-gaps.md).
- **`TextLayer`.** It lays out each label's glyphs once, at load. It is the only layer that projects on
  the CPU: its records hold `ndc_x, ndc_y, scale`, not world corners ([`layers/text.rs:540-562`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/layers/text.rs#L540-L562)). Its
  store counts road labels and placed labels.

Sources: the files named; values from a scratch test that loads both fixtures at `1dc9e10` and calls the
methods above, plus a placed-only engine built with `demo_with_scenery`; the method count from
`dist-core/wasm_engine.d.ts`.
