# 10. Errors

[↑ All documents](README.md) · [Word list](README.md#the-words-in-these-documents) · [← 9. From a point to a pixel](09-point-to-pixel.md) · [11. How it is tested →](11-testing.md)

## In short

Errors come at three times: when the engine loads, when `createScene` composes, and when a frame draws.
Most come at load, before any engine exists. The engine sends only a short code, such as `LANE_COUNT`;
the binding holds the sentence for each code. The binding's own checks throw a `MovebyError` with a code
and a sentence. A few low-level GL faults throw a plain `Error` with no code.

## The four shapes of an error

| Shape | Thrown by | `message` | `code` | Example |
|---|---|---|---|---|
| `Error`, message = code | the engine (`JsError::new(code)`) | `"LANE_COUNT"` | none | a lane span with 9 lanes |
| `Error`, message = a JS key | the studio flavor's object reader ([`decode.rs:24-26`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/decode.rs#L24-L26)) | `"laneCount"` | none | a lane span with no `laneCount` |
| `MovebyError` | the binding's checks | a sentence and a detail | `"LAYER_UNLISTED"` | a track with text, and no `text()` in the list |
| plain `Error` | GL helpers in `utils.ts` and the passes | the GL log, or a short text | none | a shader that does not compile |

`ERROR_MESSAGES[error.message]` gives the sentence for the first shape. It gives `undefined` for the
second shape, with one exception: `expr` (a shape equation that does not parse) has a sentence. A track
file cannot raise `expr`, because the file carries the compiled program, not the text.

## When each check runs

```mermaid
flowchart LR
  A["Engine.from_config_bytes"] -->|"WIRE_*"| A1["decode"]
  A1 -->|"ELEV_MISMATCH, LANE_*, TRACK_EMPTY,<br/>FIELD_*, SCENERY_*, TEXT_*"| A2["from_parts"]
  A2 --> B["createScene"]
  B -->|"LAYER_*, *_IMAGE_MISSING"| B1["list checks"]
  B1 -->|"WEBGL_UNSUPPORTED"| B2["getContext"]
  B2 -->|"SCENERY_CAPACITY, TEXT_CAPACITY,<br/>shader errors"| B3["pass constructors"]
  B3 --> C["scene.draw()"]
  C -->|"FIELD_IMAGE_MISSING"| C1["FieldPass.draw"]
```

| Stage | Check | Codes | Where | State after a fault |
|---|---|---|---|---|
| Load | the track file's frame and bytes | `WIRE_VERSION`, `WIRE_SECTION`, `WIRE_TRUNCATED`, `WIRE_TRAILING`, `WIRE_PROGRAM`, `WIRE_ROUTE` | `config_wire::decode` | no engine |
| Load | the elevation against the route | `ELEV_MISMATCH` | `Engine::from_parts` | no engine |
| Load | the lane spans (L1–L6) | `LANE_COUNT` … `LANE_COLOR` | `track::validate_lanes` | no engine |
| Load | the route has at least 2 points | `TRACK_EMPTY` | `Engine::from_parts` | no engine |
| Load | the field spans (E1–E4), then the field atlas (E5–E6) | `FIELD_RANGE`, `FIELD_END`, `FIELD_OVERLAP`; `FIELD_ATLAS_CELL`, `FIELD_ATLAS_DIMS` | `contract.rs` | no engine |
| Load | the scenery (O1–O11) | `SCENERY_ATLAS` … `SCENERY_ORIGIN` | `validate_scenery` | no engine |
| Load | the text (T1–T8) | `TEXT_FONT` … `TEXT_SHAPE` | `validate_text` | no engine |
| Compose | the layer list | `LAYER_DUPLICATE`, `LAYER_UNLISTED`, `LAYER_MISSING` | [`scene.ts:99-129`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/scene.ts#L99-L129) | no GL context asked for |
| Compose | the images | `FIELD_IMAGE_MISSING`, `SCENERY_IMAGE_MISSING`, `TEXT_IMAGE_MISSING` | [`scene.ts:136-147`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/scene.ts#L136-L147) | no GL context asked for |
| Compose | WebGL | `WEBGL_UNSUPPORTED` | [`scene.ts:249-250`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/scene.ts#L249-L250) | no scene |
| Compose | the index cap (16,383 quads) | `SCENERY_CAPACITY`, `TEXT_CAPACITY` | the pass constructors, [`utils.ts:33-40`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/utils.ts#L33-L40) | the context exists. The passes built before it keep their GL objects |
| Compose | a shader, a texture | plain `Error` | [`utils.ts:86-90`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/utils.ts#L86-L90), [`:104`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/utils.ts#L104), [`:128-130`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/utils.ts#L128-L130) | as above |
| Frame | a field tile or the field atlas is not there | `FIELD_IMAGE_MISSING` | [`field.ts:289`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/passes/field.ts#L289), [`:302`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/passes/field.ts#L302) | the road of this frame is drawn. The rest is not |

**The order at load decides the code.** A config with two faults reports the first one, in the order of
the table: `ELEV_MISMATCH`, `LANE_*`, `TRACK_EMPTY`, `FIELD_RANGE`/`END`/`OVERLAP`, `SCENERY_*`,
`TEXT_*`, `FIELD_ATLAS_*` ([`engine.rs:380-425`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/engine.rs#L380-L425)). For example, a route with fewer than 2 points and one
lane span reports `LANE_BOUNDS`, not `TRACK_EMPTY`: the lanes are checked against a route of length 0.

**"Before the canvas" holds for the list checks only.** [`scene.ts:72`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/scene.ts#L72) says that all checks run before
the canvas is touched. That is true for the list and the images. The capacity checks run after
`getContext`, inside the pass constructors.

## How a page shows a sentence

```ts
import { Engine } from "@repo/wasm-engine/core";
import { createScene, ERROR_MESSAGES, MovebyError, type Scene } from "@repo/engine-binding/scene";

let engine: Engine;
try {
  engine = Engine.from_config_bytes(bytes);
} catch (error) {
  const code = (error as Error).message;            // for example "WIRE_SECTION"
  show(code, ERROR_MESSAGES[code] ?? code);
  return;                                            // no engine: stop here
}

let scene: Scene;
try {
  scene = createScene(canvas, engine, layers);
} catch (error) {
  if (error instanceof MovebyError) show(error.code, error.message);
  else throw error;                                  // a plain GL error: no code
  return;
}
```

## The message tables

| Table | File | Codes |
|---|---|---:|
| `CORE_ERRORS` | `errors.ts` | 11 |
| `SCENE_ERRORS` | `scene.ts` | 4 |
| `ROAD_ERRORS` | `passes/road.ts` | 6 |
| `FIELD_ERRORS` | `passes/field.ts` | 6 |
| `SCENERY_ERRORS` | `passes/scenery.ts` | 13 |
| `TEXT_ERRORS` | `passes/text.ts` | 11 |

`ERROR_MESSAGES` joins the six tables ([`scene.ts:84-91`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/scene.ts#L84-L91)). `SCENE_VALUE` is in two tables, so it has 50
codes. Two examples:

| Code | Sentence |
|---|---|
| `WIRE_SECTION` | The track file has a section that is unknown, repeated, empty or out of order. Build the file again. |
| `LAYER_MISSING` | The scene lists a layer that the track does not declare. |

**The guard.** `errors.test.mts` reads the engine's Rust source. It fails when an engine code has no
sentence, or two, and when a table holds a code that nothing raises.

## No panic in a release build

The per-frame code skips a bad value instead of a panic (for example, a sprite lookup that misses does
`continue`, [`scenery_layer.rs:414-419`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/scenery_layer.rs#L414-L419)). `debug_assert!` checks run only in debug builds. Two inputs
from a hostile track file can still panic a **debug** build. See [13. Known gaps](13-known-gaps.md).

Sources: [`engine.rs:371-431`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/engine.rs#L371-L431), [`config_wire.rs:120-169`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/config_wire.rs#L120-L169), `contract.rs`, [`track.rs:459-508`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/track.rs#L459-L508),
`decode.rs`, `scene.ts`, `utils.ts`, `passes/*.ts`, `tests/errors.test.mts` at `878ceca`.
