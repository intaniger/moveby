# 5. Class diagrams

[↑ All documents](README.md) · [Word list](README.md#the-words-in-these-documents) · [← 4. The binding](04-binding.md) · [6. Coupling →](06-coupling.md)

## In short

Three diagrams. The first shows the engine's structs at run time: `Engine` holds the others, and every
layer reads `Core`. The second shows the config types that a track file becomes. The third shows the
binding's classes: `LayeredScene` holds the passes, and every pass calls `Engine`. Fields and methods
that the diagrams leave out are in pages [3](03-engine-structs.md) and [4](04-binding.md).

**How to read the arrows.**

| Arrow | Meaning here |
|---|---|
| `A *-- B` | A holds B. B lives and dies with A. |
| `A ..> B` | A reads B or calls B. A does not hold it. |
| `A <\|-- B` | B is a kind of A (extends or implements). |
| `"0..1"` | B can be absent (`Option`, or `null` in TS). |

## 1. The engine at run time

```mermaid
classDiagram
  direction LR
  class Engine {
    <<wasm_bindgen>>
    +core Core
    +road RoadLayer
    +field Option~FieldLayer~
    +scenery Option~SceneryLayer~
    +text Option~TextLayer~
    +from_config_bytes(bytes) Engine
    +layers() Vec~u8~
    +update(dt)
    +seek(meters)
    +fill_and_view() Float32Array
    +camera_basis() Vec~f32~
  }
  class Core {
    +samples Vec~TrackPoint~
    +position f32
    +time f32
    -velocity f32
    -aspect f32
    -paused bool
    +sample(s) TrackPoint
    +visible_window() Option
    +camera_at(point) Camera
    +horizon_ndc_y() f32
  }
  class Camera {
    +pos Vec3
    +forward Vec3
    +aspect f32
    +at(point) Camera
    +depth(world) f32
    +project(world) Option
    +right() Vec3
  }
  class TrackPoint {
    +arc_length f32
    +center Vec3
    +heading f32
    +surface_length f32
    +half_width f32
    +edge(sign) Vec3
  }
  class RoadLayer {
    +vbuf Vec~f32~
    -max_floats usize
    -declares_lanes bool
    +emit(core, buf)
    +dash_anchor(core) f32
  }
  class FieldLayer {
    +spans Vec~FieldSpan~
    -atlas Option~AtlasGrid~
    +ranges Vec~u32~
    +atlas_ranges Vec~f32~
    +vbuf Vec~f32~
    +emit(core, buf, ranges, atlas_ranges)
  }
  class SceneryLayer {
    +config SceneryConfig
    +triggers Vec~PropTriggers~
    -sprite_index Vec~u32~
    +vbuf Vec~f32~
    +arm(core)
    +reconcile(core)
    +emit(core, buf)
  }
  class TextLayer {
    -data TextData
    +ranges Vec~f32~
    +vbuf Vec~f32~
    +emit(core, buf, ranges)
  }
  Engine *-- Core
  Engine *-- RoadLayer
  Engine *-- "0..1" FieldLayer
  Engine *-- "0..1" SceneryLayer
  Engine *-- "0..1" TextLayer
  Core *-- "2..*" TrackPoint
  Core ..> Camera : makes one per call
  RoadLayer ..> Core : reads
  FieldLayer ..> Core : reads
  SceneryLayer ..> Core : reads
  TextLayer ..> Core : reads
```

**What each class does.** The examples use the two test tracks, `home.bin` and `track.bin`, at a canvas
shape of 16:9.

| Class | Responsibility | Example |
|---|---|---|
| `Engine` | It is the only class here that JavaScript sees. It checks the track, builds the core and the layers, and sends each call to them. | `seek(100)` calls `Core::seek`, then `SceneryLayer::reconcile`. |
| `Core` | It holds what all layers need: the route, the position and the time. It moves the position and finds the visible window. | The speed is 10 m/s. `update(0.5)` moves `position` from 0 m to 5 m. |
| `Camera` | It changes a world point into a screen point. | The eye is at `(0, 2, 0)` and looks along +Z. `project((3.25, 0, 10))` gives `(0.049, −0.054, 0.027)`: `ndc_x`, `ndc_y`, `scale`. |
| `TrackPoint` | It describes the road at one `s`: the centre, the heading, the width and the lane line style. | `home.bin`, `s = 100`: 3 lanes × 3.25 m / 2 gives `half_width` = 4.875 m. `edge(1.0)` gives the right edge, `(4.875, 0, 100)`. |
| `RoadLayer` | It writes the road quads for each frame. It drops a quad when any corner is behind the camera. | `home.bin`, `s = 0`: the road is straight, so 1 quad covers 160 m. That is 48 floats. |
| `FieldLayer` | It writes the ground beside the road. It uses the road's edge corners, so there is no gap. | `home.bin`, `s = 0`: 1 span on both sides gives 2 trapezoids, 40 floats. |
| `SceneryLayer` | It writes one card for each visible object, far cards first. It also keeps the start time of each time animation. No other layer keeps animation state. | `home.bin`, `s = 0`: 15 of 16 cards, 300 floats. The layer drops the object at `s = 0`, because that object is beside the camera, not ahead of it. |
| `TextLayer` | It places the glyphs of each label one time, at load. For each frame, it writes one quad for each visible glyph, already projected. | `track.bin`, `s = 0`: 8 glyph quads from 1 label, 160 floats. `home.bin` has no `TextLayer`. |

For all methods, see [3. The engine: structs and methods](03-engine-structs.md). For the projection math,
see [9. From a point to a pixel](09-point-to-pixel.md).

**What to look at.**

- **One owner.** `Engine` holds everything. Nothing else holds a layer struct. So the borrow checker
  sees one tree, and `emit` can take `&Core` while the macro moves the layer's `vbuf` out and back
  ([`macros.rs:38-43`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/macros.rs#L38-L43)).
- **No arrow between two layers.** That is the rule of `lib-core-and-layers`.
- **`Camera` has no owner.** `Core::camera_at` makes a new one each time a layer asks for it. It is
  two `Vec3` and one `f32` (7 floats) on the stack, so this costs almost nothing.
- **`RoadLayer` has no "0..1".** Every engine has a road struct. The JS `RoadPass` is optional.

## 2. The config that a track file becomes

```mermaid
classDiagram
  direction LR
  class EngineConfig {
    +polyline String
    +elevation Option~String~
  }
  EngineConfig *-- "0..*" LaneSpan : lane_spans
  EngineConfig *-- "0..*" FieldSpan : fields
  EngineConfig *-- "0..1" AtlasGrid : fields_atlas
  EngineConfig *-- "0..1" SceneryConfig : scenery
  EngineConfig *-- "0..1" TextConfig : text
  SceneryConfig *-- AtlasGrid : atlas
  SceneryConfig *-- "0..*" Sprite
  SceneryConfig *-- "0..*" SceneryObject
  SceneryObject *-- "0..1" SceneryAnimation : animate
  SceneryObject *-- "0..1" SceneryOscillation : oscillate
  SceneryObject *-- "0..1" SceneryShape : shape
  SceneryAnimation *-- "0..7" PropertyAnimation
  SceneryShape *-- "0..3" ShapeBinding
  ShapeBinding *-- ExprProgram
  TextConfig *-- FontConfig
  FontConfig *-- "0..*" GlyphRecord
  TextConfig *-- "0..*" RoadLabel
  RoadLabel *-- "0..1" TextAnimation
  RoadLabel *-- "0..1" TextShape
  TextAnimation *-- "0..4" PropertyAnimation
```

**What to look at.**

- **One section, one member.** ROUTE is `polyline` + `elevation`. LANES is `lane_spans`. FIELD is
  `fields` + `fields_atlas`. SCENERY is `scenery`. TEXT is `text`.
- **All of these live in `contract.rs`.** `config_wire.rs` and `decode.rs` both make this one type, so
  the two constructors meet at `Engine::from_parts`.
- **Text reuses the scenery animation types** (`PropertyAnimation`, `ShapeParam`, `ShapeBinding`).

## 3. The binding

```mermaid
classDiagram
  direction LR
  class Scene {
    <<interface>>
    +draw()
  }
  class LayeredScene {
    -gl WebGLRenderingContext
    -engine Engine
    +draw()
  }
  class BackdropPass {
    +clearToGround()
    +fillSky(horizonRow, width, height)
  }
  class RoadPass {
    +draw()
  }
  class FieldPass {
    +setFieldTexture(id, image)
    +setFieldAtlas(image)
    +draw()
  }
  class SkyPass {
    +draw(engine, groundRows, width, height)
  }
  class SceneryPass {
    +setSceneryAtlas(image)
    +draw()
  }
  class TextPass {
    +setTextAtlas(image)
    +draw()
  }
  class Engine {
    <<wasm_bindgen>>
  }
  class MovebyError {
    +code string
  }
  Scene <|.. LayeredScene
  LayeredScene *-- "0..1" BackdropPass
  LayeredScene *-- "0..1" RoadPass
  LayeredScene *-- "0..1" FieldPass
  LayeredScene *-- "0..1" SkyPass
  LayeredScene *-- "0..1" SceneryPass
  LayeredScene *-- "0..1" TextPass
  RoadPass ..> Engine : fill_and_view
  FieldPass ..> Engine : fill_field_and_view
  SceneryPass ..> Engine : fill_scenery_and_view
  TextPass ..> Engine : fill_text_and_view
  SkyPass ..> Engine : sky_parallax
  LayeredScene ..> Engine : set_aspect, horizon_ndc_y
  Error <|-- MovebyError
```

**What to look at.**

- **The JS `Engine` is the seam.** Every arrow from a pass ends at the same wasm-bindgen class. No pass
  sees a Rust type.
- **Every pass is "0..1".** `createScene` builds only the listed ones ([`scene.ts:166-189`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/scene.ts#L166-L189)).
- **The passes do not share an interface.** `SkyPass.draw` takes four arguments, `BackdropPass` has
  two methods, and the image setters have different names. `LayeredScene` knows each one by name.

Sources: `engine.rs`, `core.rs`, `camera.rs`, `track.rs`, the four `*_layer.rs`, `contract.rs`,
`scene.ts`, `passes/*.ts`, `errors.ts` at `878ceca`. The example values come from scratch programs that load
both fixtures at that commit.
