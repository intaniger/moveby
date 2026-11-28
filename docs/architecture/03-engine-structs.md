# 3. The engine: structs and methods

[↑ All documents](README.md) · [Word list](README.md#the-words-in-these-documents) · [← 2. The engine: modules](02-engine-modules.md) · [4. The binding →](04-binding.md)

## In short

Seven structs do the engine's work. `Engine` is the only one that JavaScript sees. It holds one `Core`
and one struct for each layer, and it forwards each JS call to one of them. `Core` holds the route and
the playhead. `Camera` turns a world point into a screen point. Each layer struct writes its own
vertices for one frame. The values below come from `tests/fixtures/home.bin` and `track.bin`.

## `Engine` — the façade (`engine.rs`, 439 lines)

- **Problem it solves.** JavaScript needs one object with plain methods. The engine's real state is
  split across a core and up to four layers.
- **A comparison.** A hotel front desk. A guest talks to one desk, and the desk calls the right room.
- **Holds.** `core: Core`, `road: RoadLayer`, `field: Option<FieldLayer>`, `scenery:
  Option<SceneryLayer>`, `text: Option<TextLayer>` ([`engine.rs:31-50`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/engine.rs#L31-L50)). The fields are
  `#[wasm_bindgen(skip)] pub`: JS cannot see them, but `tests/` can.

The 29 JS methods, by job:

| Job | Methods | in → out, with a real value |
|---|---|---|
| Build | `from_config_bytes(bytes)`; `new(config)` on the studio flavor | 343 B of `home.bin` → an `Engine`, or an `Error` whose message is a code |
| Describe the track | `layers()`, `track_length()` | `home.bin` → `[1, 2, 3, 4]` and 2,699.17 m |
| Move | `update(dt)`, `seek(m)`, `set_paused`, `set_velocity`, `position()`, `time()`, `velocity()` | `seek(100)` → `position()` = 100 |
| Viewport | `set_aspect(a)`, `aspect()` | `set_aspect(16/9)`. A value ≤ 0 or not finite is ignored |
| Camera uniforms | `camera_basis()`, `camera_depth()`, `depth_bounds()`, `near_plane()`, `dash_anchor()` | home at `s = 0`: `camera_basis()` = `[0, 2, 0, 0, 0, 1]` (eye, then forward) |
| Backdrop and sky | `horizon_ndc_y()`, `sky_parallax()` | home at `s = 0`: −0.000203 |
| Store sizes | `max_draw_bytes()`, `max_field_draw_bytes()`, `max_scenery_draw_bytes()`, `max_text_draw_bytes()` | home: 12,288 · 10,560 · 1,280 · 0 bytes |
| Emit, one layer | `fill_and_view()`, `fill_field_and_view()`, `fill_scenery_and_view()`, `fill_text_and_view()` | home at `s = 0`: views of 48 · 40 · 300 · 0 floats |
| Draw ranges | `field_draw_ranges()`, `field_atlas_draw_ranges()`, `text_draw_ranges()` | home at `s = 0`, atlas ranges: `[0.00098, 0.00098, 0.49902, 0.49902, 0, 8]` |

`layers()` answers from the engine's own state, not from the file. A track built from a JS object answers the same way. From [`engine.rs:175-189`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/engine.rs#L175-L189):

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

- **`from_parts`** (Rust only, [`engine.rs:371-431`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/engine.rs#L371-L431)) is the one build path. Both constructors call it.
  It runs every check in a fixed order and returns only a whole engine.
- **The store methods are generated.** `zero_copy_pass!` writes the size, fill and refill methods of
  each layer ([`engine.rs:52-94`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/engine.rs#L52-L94)). An absent layer gives size 0 and an empty view.
- **Limit.** Each layer adds methods to this one struct. [12. How to add a layer](12-adding-a-layer.md)
  counts them.

## `Core` — the route and the playhead (`core.rs`, 218 lines)

- **Problem it solves.** Every layer needs the same facts for this frame: where the camera is, which part
  of the route is visible, and the time.
- **A comparison.** The playhead of a video editor, plus the film it moves over.
- **Holds.** `samples: Vec<TrackPoint>`, `position`, `time`, `velocity`, `aspect`, `paused`.

| Method | in → out |
|---|---|
| `sample(s)` | `s` → the `TrackPoint` at `s`, interpolated between the two samples around it (binary search) |
| `visible_window()` | → `(w_lo, w_hi, start, end)`. Home at `position = 0`: `(0.25, 160.25, 1, 1)`: no sample inside, so one quad |
| `camera_at(point)` | a `TrackPoint` → a `Camera` with the live aspect. The one place where the aspect enters |
| `horizon_ndc_y()` | → the highest on-screen `ndc_y` of the road's centre and edges near the window |
| `sky_parallax()` | → `−sin(heading) · 0.25`: the cloud shift on a bend |
| `advance(dt)`, `seek(m)` | move `position` (and `time` for `advance`). `seek` clamps to `[0, track_length]` |

- **Limit.** `position` and `samples` are `pub`. The layers read them as fields, not through methods.

## `Camera` — from a world point to the screen (`camera.rs`, 124 lines)

- **Problem it solves.** A world point must become a screen point and a depth.
- **Holds.** `pos` (the eye, 2 m above the road centre), `forward` (the road's heading, `y = 0`),
  `aspect`.

| Method | in → out |
|---|---|
| `at(point)` | a `TrackPoint` → eye `center + (0, 2, 0)`, forward `(sin θ, 0, cos θ)` |
| `depth(world)` | a point → `cz`, its distance along `forward` |
| `project(world)` | a point → `(ndc_x, ndc_y, scale)`, or `None` when `cz < 0.0001` |
| `right()` | → `(forward.z, 0, −forward.x)`. Derived, never stored |

The math, with numbers, is in [9. From a point to a pixel](09-point-to-pixel.md).

## The four layer structs

Each layer struct has the same shape: a constructor that checks and sizes, an `emit(&self, core, …)`
that writes this frame, a `vbuf` store and its `max_floats`. Each reads `Core` and no other layer.

| Struct | Problem it solves | Holds | `emit` writes |
|---|---|---|---|
| `RoadLayer` (`road_layer.rs`) | Draw the road surface and its lane lines | `vbuf`, `max_floats`, `declares_lanes` | One quad per strip of the visible window, 4 records of 12 floats |
| `FieldLayer` (`field_layer.rs`) | Draw textured ground beside the road | `spans`, `atlas`, `ranges`, `atlas_ranges`, `vbuf`, `max_floats` | Per side, one trapezoid per strip that a span covers, with 4 records of 5 floats |
| `SceneryLayer` (`scenery_layer.rs`) | Draw billboards that can spring, wobble or follow an equation | `config`, `triggers`, `sprite_index`, `max_s_displacement`, `vbuf`, `max_floats` | One card per visible object, far to near, with 4 records of 5 floats |
| `TextLayer` (`text_layer.rs`) | Draw labels from a glyph sheet | the laid-out labels, `ranges`, `max_s_displacement`, `vbuf`, `max_floats` | One quad per glyph, far to near, with 4 records of 5 floats, already projected |

Real output, at `s = 0`, aspect 16:9:

| Struct | `home.bin` | `track.bin` |
|---|---|---|
| `RoadLayer` | 1 quad (48 floats); store 64 quads | 321 quads (15,408 floats); store 327 quads |
| `FieldLayer` | 2 trapezoids (40 floats), one atlas bucket | 642 trapezoids (12,840 floats) |
| `SceneryLayer` | 15 of 16 cards (300 floats) | 4 cards (80 floats) |
| `TextLayer` | absent | 8 glyph quads (160 floats), 1 label range |

Points to know about each struct:

- **`RoadLayer`.** It is the only layer struct that every engine has, because every track has a route.
  It drops a whole quad when any corner has `cz < 0.0001` ([`road_layer.rs:119-125`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/road_layer.rs#L119-L125)). The shader cannot
  do this: one vertex does not see its quad's other corners.
- **`FieldLayer`.** It reuses the road's window and the road's own edge corners, so the ground meets the
  road with no gap. It writes "file" spans first, grouped by `texture_id`, then one bucket for each
  atlas-cell span ([`field_layer.rs:107-162`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/field_layer.rs#L107-L162)). A track file can carry only atlas-cell spans.
- **`SceneryLayer`.** It is the only layer with state that changes between frames: `triggers`, the arm
  time of each time-driven spring. `Engine::update` calls `arm`, and `Engine::seek` calls `reconcile`
  ([`engine.rs:200-226`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/engine.rs#L200-L226)). Its emit sorts cards by `cz`, far first, so the alpha blend comes out right.
- **`TextLayer`.** It lays out each label's glyphs once, at load. It is the only layer that projects on
  the CPU: its records hold `ndc_x, ndc_y, scale`, not world corners ([`text_layer.rs:368-390`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/text_layer.rs#L368-L390)).

Sources: the files named; values from a scratch program that loads both fixtures at `878ceca` and calls
the methods above.
