// scene.ts — one scene from a list of layers (decision 15). The page says WHICH layers; the library draws
// them in its own order, whatever the order of the list.
//
//   const scene = createScene(canvas, engine, [backdrop({ … }), road(), sky(), scenery({ atlas })]);
//   engine.seek(position);   // the page moves the engine
//   scene.draw();            // the library draws one frame

/// <reference path="./glsl.d.ts" />
import type { Engine } from "@repo/wasm-engine";
import { CORE_ERRORS, MovebyError } from "./errors";
import { BackdropPass, type Rgb } from "./passes/backdrop";
import {
  FIELD_ERRORS, FieldPass, ROAD_ERRORS, RoadPass, SCENERY_ERRORS, SceneryPass, SkyPass, TEXT_ERRORS,
  TextPass,
} from "./passes";
import { SCENE_MODULE_ERRORS, Track } from "./scene-module";
import { CameraViews, decodeAtlas } from "./utils";

export { CORE_ERRORS, MovebyError } from "./errors";
export type { Rgb } from "./passes/backdrop";
export { FIELD_ERRORS, ROAD_ERRORS, SCENERY_ERRORS, TEXT_ERRORS } from "./passes";
// The scene-module surface rides this one module (lib-package: the package's single entry flows
// through here — a re-export at the entry itself loses the functions under bun's bundler, while the
// binding's own relative re-export survives).
export { SCENE_MODULE_ERRORS, asset, loadTrack, trackTypes, type Asset, type LoadInputs, type Track } from "./scene-module";

// ── The layers ────────────────────────────────────────────────────────────────
// A layer is a plain description: its kind and its inputs. Nothing happens until createScene.

export type Layer =
  | { kind: "backdrop"; ground: Rgb; sky: Rgb }
  | { kind: "road"; asphalt: Rgb }
  | { kind: "field"; atlas?: TexImageSource | string; textures?: Readonly<Record<number, TexImageSource>> }
  | { kind: "sky" }
  | { kind: "scenery"; atlas: TexImageSource | string }
  | { kind: "text"; atlas: TexImageSource | string };

type LayerKind = Layer["kind"];

/// The ground colour below the horizon and the sky colour above it. Neutral when left out (decision 33).
export function backdrop({
  ground = [0, 0, 0],
  sky: skyColor = [1, 1, 1],
}: { ground?: Rgb; sky?: Rgb } = {}): Layer {
  return { kind: "backdrop", ground, sky: skyColor };
}

/// The road surface along the route, with the track's lanes. `asphalt` is the colour of the surface, each
/// part from 0 to 1: grey when left out. One colour for the whole road, set when the scene is made.
export function road({ asphalt = [0.43, 0.43, 0.43] }: { asphalt?: Rgb } = {}): Layer {
  return { kind: "road", asphalt };
}

/// The textured ground. `atlas` is the sheet for atlas-cell spans — an image, or a URL the library
/// fetches and decodes itself; `textures` holds one power-of-two tile for each `texture_id` of the
/// other spans. At least one of the two is needed.
export function field(inputs: {
  atlas?: TexImageSource | string;
  textures?: Readonly<Record<number, TexImageSource>>;
}): Layer {
  return { kind: "field", ...inputs };
}

/// The clouds above the horizon.
export function sky(): Layer {
  return { kind: "sky" };
}

/// The billboards beside the road, drawn from a sprite sheet: an image, or a URL the library
/// fetches and decodes itself (decision 6). The pass draws nothing until the sheet arrives.
export function scenery({ atlas }: { atlas: TexImageSource | string }): Layer {
  return { kind: "scenery", atlas };
}

/// The labels in the world, drawn from a glyph sheet: an image, or a URL the library fetches and
/// decodes itself (decision 6). The pass draws nothing until the sheet arrives.
export function text({ atlas }: { atlas: TexImageSource | string }): Layer {
  return { kind: "text", atlas };
}

// ── The checks ────────────────────────────────────────────────────────────────
// All of them run before the canvas is touched: a rejected list leaves no half-built GL state.

/// The scene's own codes: its layer list, its canvas, its source (an engine, or a track), and its
/// atlases.
export const SCENE_ERRORS = {
  LAYER_DUPLICATE: "The scene lists the same layer twice.",
  LAYER_UNLISTED: "The track declares a layer that the scene does not list.",
  LAYER_MISSING: "The scene lists a layer that the track does not declare.",
  WEBGL_UNSUPPORTED: "This browser gave no WebGL context for the canvas.",
  SCENE_NO_TRACK:
    "This scene draws an engine the page moves itself, so it takes no dynamic inputs: scene.draw({ … }) needs a track from loadTrack.",
  SCENE_ATLAS: "An atlas the scene names as a URL could not be fetched or decoded.",
} as const;

/// Every code the library and its engine raise, with its message. An engine error arrives as an `Error`
/// whose message is the code, so `ERROR_MESSAGES[error.message]` is its text.
export const ERROR_MESSAGES: Readonly<Record<string, string>> = {
  ...CORE_ERRORS,
  ...SCENE_ERRORS,
  ...ROAD_ERRORS,
  ...FIELD_ERRORS,
  ...SCENERY_ERRORS,
  ...TEXT_ERRORS,
  ...SCENE_MODULE_ERRORS,
};

function sceneError(code: keyof typeof SCENE_ERRORS, detail: string): MovebyError {
  return new MovebyError(code, `${SCENE_ERRORS[code]} (${detail})`);
}

type Listed = { [K in LayerKind]?: Extract<Layer, { kind: K }> };

function listByKind(layers: readonly Layer[]): Listed {
  const listed: Record<string, Layer> = {};
  for (const layer of layers) {
    if (listed[layer.kind]) throw sceneError("LAYER_DUPLICATE", `${layer.kind}()`);
    listed[layer.kind] = layer;
  }
  return listed as Listed;
}

// The track file's section tags (config_wire.rs `SectionTag`), as `engine.layers()` reports them, and the
// layer that draws each. Tag 1, ROUTE, belongs to the core: every track has it and it needs no layer.
const ROUTE_TAG = 1;
const SECTION_LAYER: Record<number, LayerKind> = { 2: "road", 3: "field", 4: "scenery", 5: "text" };

/// Listed ⇔ declared. A track section with no listed layer, or a listed layer with no section, is an
/// error. road() is never missing, because it draws the route with lanes or without; backdrop() and sky()
/// have no section.
function checkDeclared(listed: Listed, declared: Uint8Array): void {
  for (const tag of declared) {
    if (tag === ROUTE_TAG) continue;
    const kind = SECTION_LAYER[tag];
    if (!kind || !listed[kind]) {
      throw sceneError("LAYER_UNLISTED", kind ? `list ${kind}()` : `unknown section ${tag}`);
    }
  }
  for (const [tag, kind] of Object.entries(SECTION_LAYER)) {
    if (kind !== "road" && listed[kind] && !declared.includes(Number(tag))) {
      throw sceneError("LAYER_MISSING", `${kind}()`);
    }
  }
}

function imageError(code: string, message: string, detail: string): MovebyError {
  return new MovebyError(code, `${message} (${detail})`);
}

/// A layer that draws from an image must name its sheet: an image, which it must have now, or a
/// URL, whose fetch `scene.ready` carries (a URL layer that could not load is a rejected promise,
/// not a silent blank).
function checkImages(listed: Listed): void {
  const { field: ground, scenery: sprites, text: labels } = listed;
  if (ground && !ground.atlas && Object.keys(ground.textures ?? {}).length === 0) {
    throw imageError("FIELD_IMAGE_MISSING", FIELD_ERRORS.FIELD_IMAGE_MISSING, "field() needs atlas or textures");
  }
  if (sprites && !sprites.atlas) {
    throw imageError("SCENERY_IMAGE_MISSING", SCENERY_ERRORS.SCENERY_IMAGE_MISSING, "scenery() needs atlas");
  }
  if (labels && !labels.atlas) {
    throw imageError("TEXT_IMAGE_MISSING", TEXT_ERRORS.TEXT_IMAGE_MISSING, "text() needs atlas");
  }
}

/// The asphalt colour is three numbers, each from 0 to 1. GL clamps a part out of range when it writes
/// the pixel, so a bad colour would draw wrong with no error.
function checkAsphalt(listed: Listed): void {
  if (!listed.road) return;
  const asphalt: unknown = listed.road.asphalt;
  const ok =
    Array.isArray(asphalt) &&
    asphalt.length === 3 &&
    // Array.from first: `every` skips a hole, so an array with a missing part would pass.
    Array.from(asphalt).every((part) => typeof part === "number" && part >= 0 && part <= 1);
  if (!ok) {
    throw new MovebyError("ROAD_ASPHALT", `${ROAD_ERRORS.ROAD_ASPHALT} (road({ asphalt }))`);
  }
}

// ── The scene ─────────────────────────────────────────────────────────────────

/// A scene: a canvas, an engine or a track, and the listed layers.
/// `Dynamic` is the scene module's `SceneDynamic` type (the file `moveby build` writes to
/// `track.d.ts`) for a track from `loadTrack`; `never` for an engine the page moves itself.
export interface Scene<Dynamic = never> {
  /// Draw one frame from the engine's current state: the state the page moved the engine to, or —
  /// over a track — the one its last accepted frame left.
  draw(): void;
  /// One frame of the scene module, then the passes: read the dynamic inputs, call `$fill`, gather
  /// the values into the engine, commit, seek — then draw.
  draw(dynamic: Dynamic): void;
  /// Drop every `delta` snapshot of the scene module, for a replay from the start. Nothing to drop
  /// over an engine alone.
  reset(): void;
  /// Resolves when every atlas the scene names as a URL has been fetched, decoded and uploaded
  /// (decision 6: the passes draw nothing until then, so a page may draw while a sheet loads).
  /// Rejects with a `SCENE_ATLAS` `MovebyError` when one cannot be fetched or decoded. A scene of
  /// images only is ready at once.
  readonly ready: Promise<void>;
}

/// The one scene class, under one interface: with a track its `draw(dynamic)` runs the scene module's
/// frame, over an engine alone it takes none. Which one a page holds is a type-level fact (the two
/// `createScene` overloads).
class LayeredScene implements Scene<object> {
  private gl: WebGLRenderingContext;
  private engine: Engine;
  /// The scene module of a track; nothing for an engine the page moves itself.
  private track: Track | null;
  private backdrop: BackdropPass | null = null;
  private road: RoadPass | null = null;
  private field: FieldPass | null = null;
  private sky: SkyPass | null = null;
  private scenery: SceneryPass | null = null;
  private text: TextPass | null = null;
  /// The camera of the frame, as views over the engine's scratch: made once, filled once per frame.
  private camera: CameraViews;
  /// The late parts of the scene: one promise per atlas given as a URL. `scene.ready` is all of them.
  readonly ready: Promise<void>;

  constructor(gl: WebGLRenderingContext, engine: Engine, listed: Listed, track: Track | null) {
    this.gl = gl;
    this.engine = engine;
    this.track = track;
    this.camera = new CameraViews(engine);
    const late: Promise<void>[] = [];
    if (listed.backdrop) {
      this.backdrop = new BackdropPass(gl, listed.backdrop.ground, listed.backdrop.sky);
    }
    if (listed.road) this.road = new RoadPass(gl, engine, listed.road.asphalt);
    if (listed.sky) this.sky = new SkyPass(gl);
    if (listed.field) {
      const field = new FieldPass(gl, engine);
      this.field = field;
      const atlas = listed.field.atlas;
      if (typeof atlas === "string") {
        late.push(this.lateAtlas(atlas, (bitmap) => field.setFieldAtlas(bitmap)));
      } else if (atlas !== undefined) {
        field.setFieldAtlas(atlas);
      }
      for (const [id, tile] of Object.entries(listed.field.textures ?? {})) {
        field.setFieldTexture(Number(id), tile);
      }
    }
    if (listed.scenery) {
      const scenery = new SceneryPass(gl, engine);
      this.scenery = scenery;
      const atlas = listed.scenery.atlas;
      if (typeof atlas === "string") {
        late.push(this.lateAtlas(atlas, (bitmap) => scenery.setSceneryAtlas(bitmap)));
      } else {
        scenery.setSceneryAtlas(atlas);
      }
    }
    if (listed.text) {
      const text = new TextPass(gl, engine);
      this.text = text;
      const atlas = listed.text.atlas;
      if (typeof atlas === "string") {
        late.push(this.lateAtlas(atlas, (bitmap) => text.setTextAtlas(bitmap)));
      } else {
        text.setTextAtlas(atlas);
      }
    }
    // `Promise.all` of a list resolves with the list; `ready` carries only its settling.
    this.ready = Promise.all(late).then(() => undefined);
  }

  /// One URL atlas: fetch and decode it with the texture contract's options, then upload it when it
  /// arrives — the pass draws nothing before that. A fault is the scene's `SCENE_ATLAS`, naming the
  /// URL and the reason (decision 102).
  private lateAtlas(url: string, upload: (bitmap: ImageBitmap) => void): Promise<void> {
    return decodeAtlas(url).then(upload, (reason) => {
      throw sceneError("SCENE_ATLAS", `${url}: ${reason instanceof Error ? reason.message : String(reason)}`);
    });
  }

  draw(dynamic?: object): void {
    const { gl, engine } = this;
    const canvas = gl.canvas as HTMLCanvasElement;

    // The scene module's frame comes first: everything below reads the engine's position and camera
    // as this frame left them (the horizon, every pass).
    if (dynamic !== undefined) {
      if (!this.track) throw sceneError("SCENE_NO_TRACK", "scene.draw");
      this.track.draw(dynamic);
    }

    // The canvas pixel size follows its CSS display size, or the picture is blurry or stretched.
    if (canvas.width !== canvas.clientWidth || canvas.height !== canvas.clientHeight) {
      canvas.width = canvas.clientWidth;
      canvas.height = canvas.clientHeight;
    }
    // The engine divides ndc_x by canvasW/canvasH, so a landscape canvas does not stretch the scene. It
    // ignores a degenerate (0-height) ratio.
    engine.set_aspect(canvas.width / canvas.height);
    gl.viewport(0, 0, canvas.width, canvas.height);

    // The canvas row of the visible horizon, counted from the bottom: the highest point of the road ribbon
    // in the visible window (ndc_y ∈ [-1, 1]). The backdrop and the sky layer both draw above it.
    const horizonRow = Math.max(
      0,
      Math.min(canvas.height, Math.round(((engine.horizon_ndc_y() + 1) / 2) * canvas.height)),
    );

    // Depth is cleared every frame, whatever the layers are. The backdrop clears it together with the
    // colour. With no backdrop the library clears no colour, and a pixel that no layer draws is BLACK on
    // this opaque canvas: the browser clears the drawing buffer after each frame it shows (WebGL 1.0 §2.2).
    // A page that wants the last frame to stay makes the context itself, before createScene, with
    // `preserveDrawingBuffer: true`.
    if (this.backdrop) this.backdrop.clearToGround();
    else gl.clear(gl.DEPTH_BUFFER_BIT);

    // Keep the nearest fragment of each pixel. LEQUAL, not LESS: text may sit at a billboard's depth.
    gl.enable(gl.DEPTH_TEST);
    gl.depthFunc(gl.LEQUAL);

    // THE ORDER is a correctness rule, and it is the library's, not the page's. Road and field are opaque
    // and write depth. Scenery and text blend, so they need that depth and must come after the sky.
    // The camera is written once for the frame, here: the road, the field and the scenery read the same six
    // floats, and no pass makes its own copy. The position is final by now (the scene module's frame ran first).
    engine.fill_camera();
    this.road?.draw(this.camera);
    this.field?.draw(this.camera);
    this.backdrop?.fillSky(horizonRow, canvas.width, canvas.height);
    this.sky?.draw(engine, horizonRow, canvas.width, canvas.height);
    this.scenery?.draw(this.camera);
    this.text?.draw();
  }

  reset(): void {
    this.track?.reset();
  }
}

/// Build a scene over a track from `loadTrack`. `scene.draw(dynamic)` runs the scene module's frame,
/// then the layers. `Dynamic` is the track's `SceneDynamic` type.
export function createScene<Dynamic extends object>(
  canvas: HTMLCanvasElement,
  track: Track,
  layers: readonly Layer[],
): Scene<Dynamic>;
/// Build a scene over an engine the page moves itself. `scene.draw()` draws its current state.
export function createScene(
  canvas: HTMLCanvasElement,
  engine: Engine,
  layers: readonly Layer[],
): Scene;
export function createScene(
  canvas: HTMLCanvasElement,
  source: Engine | Track,
  layers: readonly Layer[],
): Scene<object> {
  const track = source instanceof Track ? source : null;
  const engine = source instanceof Track ? source.engine : source;
  const listed = listByKind(layers);
  checkDeclared(listed, engine.layers());
  checkImages(listed);
  checkAsphalt(listed);

  // { alpha: false }: the canvas is opaque. With WebGL's default, the browser composites the canvas's own
  // alpha channel, and a blended layer writes an alpha below 1 there: the page behind shows through.
  // A canvas's context is fixed at its FIRST getContext call. A page that probes the canvas for WebGL
  // support before this must pass the same option.
  const gl = canvas.getContext("webgl", { alpha: false });
  if (!gl) throw sceneError("WEBGL_UNSUPPORTED", "getContext('webgl')");

  return new LayeredScene(gl, engine, listed, track);
}
