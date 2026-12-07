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
  FIELD_ERRORS, FieldPass, GlowPass, ROAD_ERRORS, RoadPass, SCENERY_ERRORS, SceneryPass, SkyPass,
  TEXT_ERRORS, TextPass,
} from "./passes";
import { SCENE_MODULE_ERRORS, Track } from "./scene-module";
import { CameraViews, Lighting, assertQuadCapacity, decodeImage, lightCount } from "./utils";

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
  | { kind: "backdrop"; ground: Rgb; sky: SkyInput }
  | { kind: "road"; asphalt: Rgb }
  | { kind: "field"; atlas?: TexImageSource | string; textures?: Readonly<Record<number, TexImageSource>> }
  | { kind: "sky" }
  | { kind: "scenery"; atlas: TexImageSource | string }
  | { kind: "text"; atlas: TexImageSource | string }
  | { kind: "lighting"; maxLights: number };

type LayerKind = Layer["kind"];

/// The sky of `backdrop()`: a colour, an image, a URL the library fetches and decodes itself, or the sky
/// object — an image or a URL with the colour under it (`color`) and the part of the canvas height that the
/// image takes (`share`).
type SkyInput =
  | Rgb
  | TexImageSource
  | string
  | { image: TexImageSource | string; color?: Rgb; share?: number };

/// The ground colour below the horizon and the sky above it. Neutral when left out (decision 33). An image
/// sky stands on the horizon, `share` of the canvas height tall (0.5 when left out), over `color` (white
/// when left out). Its width follows its aspect, and it moves with the heading as the clouds do: no edge
/// shows while it is drawn at least 1.25 canvas widths wide.
export function backdrop({
  ground = [0, 0, 0],
  sky: above = [1, 1, 1],
}: { ground?: Rgb; sky?: SkyInput } = {}): Layer {
  return { kind: "backdrop", ground, sky: above };
}

/// The forms of `sky` read as one shape: the colour of the band, the image or URL if the form has one, and
/// the image's share. An array is a colour. An object with an `image` key is the sky object. Everything else
/// — a string too — is the image itself. `checkSky` rejects what this reads wrong, before the canvas is
/// touched.
function readSky(input: SkyInput): { color: Rgb; share: number; image?: TexImageSource | string } {
  if (Array.isArray(input)) return { color: input as Rgb, share: 0.5 };
  const form =
    typeof input === "object" && input !== null && "image" in input ? input : { image: input as TexImageSource | string };
  const { image, color = [1, 1, 1] as const, share = 0.5 } = form;
  return { color, share, image };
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

/// The light of the scene: what the scene's `light()` objects, its `ambient_r, ambient_g, ambient_b`
/// and its `sky_r, sky_g, sky_b` fields draw. A scene that writes any of them must list this layer.
/// `maxLights` is how many lights light the road, the ground, the cards and the labels at once: the
/// nearest ones. 8 when left out. A device with few fragment uniforms may hold fewer. Every glow draws,
/// whatever `maxLights` is.
export function lighting({ maxLights = 8 }: { maxLights?: number } = {}): Layer {
  return { kind: "lighting", maxLights };
}

// ── The checks ────────────────────────────────────────────────────────────────
// All of them run before the canvas is touched: a rejected list leaves no half-built GL state.

/// The scene's own codes: its layer list, its canvas, its source (an engine, or a track), and its
/// images (the atlases and the sky image).
export const SCENE_ERRORS = {
  LAYER_DUPLICATE: "The scene lists the same layer twice.",
  LAYER_UNLISTED: "The track declares a layer that the scene does not list.",
  LAYER_MISSING: "The scene lists a layer that the track does not declare.",
  WEBGL_UNSUPPORTED: "This browser gave no WebGL context for the canvas.",
  SCENE_NO_TRACK:
    "This scene draws an engine the page moves itself, so it takes no dynamic inputs: scene.draw({ … }) needs a track from loadTrack.",
  SCENE_ATLAS: "An image the scene names as a URL could not be fetched or decoded.",
  SCENE_ASSET_IMAGE: "An asset's image was not written into the scenery sheet.",
  SCENE_IMAGE_SIZE: "An image the scene names is larger than the largest texture of this device.",
  SCENE_IMAGE_MISSING: "The sky of backdrop() is not a colour and holds no image.",
  SCENE_IMAGE_SHARE: "The share of a sky image is a number above 0 and at most 1.",
  LIGHTING_MAX: "The maxLights of lighting() is a whole number above 0.",
  LIGHTING_CAPACITY: "The scene has more lights than one draw can index.",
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
// layer that draws each. Tag 1, ROUTE, belongs to the core: every track has it and it needs no layer. Tag 6
// is no section of the file: the scene's rows bring the light, and `lighting()` draws it.
const ROUTE_TAG = 1;
const SECTION_LAYER: Record<number, LayerKind> = { 2: "road", 3: "field", 4: "scenery", 5: "text", 6: "lighting" };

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
  checkSky(listed);
}

/// A `sky` that is not a colour must hold an image, and its share must be a part of the canvas height. A
/// plain object is never a browser image, so `{ img: … }` is a sky object with its key misspelled.
function checkSky(listed: Listed): void {
  const input: unknown = listed.backdrop?.sky;
  if (input === undefined || Array.isArray(input)) return;
  const { image, share } = readSky(input as SkyInput);
  const prototype: unknown = image ? Object.getPrototypeOf(image) : null;
  if (!image || prototype === Object.prototype || prototype === null) {
    throw sceneError("SCENE_IMAGE_MISSING", "backdrop({ sky })");
  }
  // Written as "is a number inside the range": NaN fails both comparisons.
  if (!(typeof share === "number" && share > 0 && share <= 1)) {
    throw sceneError("SCENE_IMAGE_SHARE", "backdrop({ sky: { share } })");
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

/// `maxLights` is a whole number above 0. GL clamps nothing here, and a program cannot loop over a
/// fractional count of lights, so a bad value is refused before the canvas is touched.
function checkLighting(listed: Listed): void {
  const max = listed.lighting?.maxLights;
  // Written as "is a whole number above 0": NaN and infinity fail both.
  if (max !== undefined && !(Number.isInteger(max) && max > 0)) {
    throw new MovebyError("LIGHTING_MAX", `${SCENE_ERRORS.LIGHTING_MAX} (lighting({ maxLights }))`);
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
  /// Resolves when every image the scene names as a URL — an atlas, or the sky image — has been fetched,
  /// decoded and uploaded (decision 6: the passes draw nothing of it until then, so a page may draw while
  /// it loads; the sky shows its colour). Rejects with a `SCENE_ATLAS` `MovebyError` when one cannot be
  /// fetched or decoded, and with `SCENE_IMAGE_SIZE` when the sky image is larger than the device takes. A
  /// scene with no URL is ready at once.
  readonly ready: Promise<void>;
  /// Write `image` into the cell block of the asset `name`, on the scenery sheet the GPU already
  /// holds; the next `draw` shows it on every object that binds the asset (asset-image.md). The
  /// scene declares the asset and its objects at the build, and the load fixes the cell (decision
  /// 77) — the page gives only the image, at any time after the sheet is uploaded. The image fills
  /// the block: give the record the image's shape, or the image stretches onto the card. Await
  /// `ready` first when the sheet is a URL. A second write to one asset replaces the first.
  /// Refusals, each a `SCENE_ASSET_IMAGE` before any GL call: a scene over an engine alone, an
  /// unknown name, a sheet not uploaded, an image of 0 × 0, an `ImageData` of another size than
  /// the block, and a sheet of another pixel size than its grid.
  setAssetImage(name: string, image: TexImageSource): void;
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
  /// The light of the frame for a scene that lists `lighting()`: how many lights its programs loop over,
  /// and the frame's light as views over the engine's scratch. `null` for an unlit scene, which compiles
  /// the shader files as they are and makes no light call.
  private lighting: Lighting | null;
  /// The halos of the scene's lights; `null` for a scene with no `light()`.
  private glow: GlowPass | null = null;
  /// The late parts of the scene: one promise per image given as a URL. `scene.ready` is all of them.
  readonly ready: Promise<void>;

  constructor(gl: WebGLRenderingContext, engine: Engine, listed: Listed, track: Track | null) {
    this.gl = gl;
    this.engine = engine;
    this.track = track;
    this.camera = new CameraViews(engine);
    // The light comes first: every pass is compiled lit or unlit, by whether the scene lists the layer.
    if (listed.lighting) {
      this.lighting = new Lighting(engine, lightCount(gl, engine.light_count(), listed.lighting.maxLights));
    } else {
      this.lighting = null;
    }
    const lit = this.lighting?.count ?? null;
    const late: Promise<void>[] = [];
    if (listed.backdrop) {
      const { color, share, image } = readSky(listed.backdrop.sky);
      const backdrop = new BackdropPass(gl, listed.backdrop.ground, color, share, lit);
      this.backdrop = backdrop;
      const upload = (source: TexImageSource) =>
        backdrop.setSkyImage(source, "SCENE_IMAGE_SIZE", SCENE_ERRORS.SCENE_IMAGE_SIZE);
      if (typeof image === "string") {
        // Premultiplied at the decode: the unpack flag of the upload does not apply to an ImageBitmap.
        late.push(this.lateImage(image, upload, "premultiply"));
      } else if (image !== undefined) {
        upload(image);
      }
    }
    if (listed.road) this.road = new RoadPass(gl, engine, listed.road.asphalt, lit);
    if (listed.sky) this.sky = new SkyPass(gl, lit);
    if (listed.field) {
      const field = new FieldPass(gl, engine, lit);
      this.field = field;
      const atlas = listed.field.atlas;
      if (typeof atlas === "string") {
        late.push(this.lateImage(atlas, (bitmap) => field.setFieldAtlas(bitmap)));
      } else if (atlas !== undefined) {
        field.setFieldAtlas(atlas);
      }
      for (const [id, tile] of Object.entries(listed.field.textures ?? {})) {
        field.setFieldTexture(Number(id), tile);
      }
    }
    if (listed.scenery) {
      const scenery = new SceneryPass(gl, engine, lit);
      this.scenery = scenery;
      const atlas = listed.scenery.atlas;
      if (typeof atlas === "string") {
        late.push(this.lateImage(atlas, (bitmap) => scenery.setSceneryAtlas(bitmap)));
      } else {
        scenery.setSceneryAtlas(atlas);
      }
    }
    // Each light may show a halo, whatever `maxLights` is: one quad each.
    if (listed.lighting && engine.light_count() > 0) {
      assertQuadCapacity("glow", engine.light_count(), "LIGHTING_CAPACITY", SCENE_ERRORS.LIGHTING_CAPACITY);
      this.glow = new GlowPass(gl, engine);
    }
    if (listed.text) {
      const text = new TextPass(gl, engine, lit);
      this.text = text;
      const atlas = listed.text.atlas;
      if (typeof atlas === "string") {
        late.push(this.lateImage(atlas, (bitmap) => text.setTextAtlas(bitmap)));
      } else {
        text.setTextAtlas(atlas);
      }
    }
    // `Promise.all` of a list resolves with the list; `ready` carries only its settling.
    this.ready = Promise.all(late).then(() => undefined);
  }

  /// One URL image: fetch and decode it, then upload it when it arrives — the pass draws nothing of it
  /// before that. A fetch or decode fault is the scene's `SCENE_ATLAS`, naming the URL and the reason
  /// (decision 102). A fault that the upload throws rejects as itself: it is not caught here. An atlas
  /// decodes straight (`"none"`); the sky image decodes premultiplied.
  private lateImage(
    url: string,
    upload: (bitmap: ImageBitmap) => void,
    premultiplyAlpha: PremultiplyAlpha = "none",
  ): Promise<void> {
    return decodeImage(url, premultiplyAlpha).then(upload, (reason) => {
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
    //
    // The light of the frame is written before anything reads it: the ground clear is the first reader.
    // Every lit pass and both clears then read the same scratch, and no pass makes its own copy.
    if (this.lighting) engine.fill_lights();
    const lit = this.lighting;
    if (this.backdrop) this.backdrop.clearToGround(lit?.current().ambient ?? null);
    else gl.clear(gl.DEPTH_BUFFER_BIT);

    // Keep the nearest fragment of each pixel. LEQUAL, not LESS: text may sit at a billboard's depth.
    gl.enable(gl.DEPTH_TEST);
    gl.depthFunc(gl.LEQUAL);

    // THE ORDER is a correctness rule, and it is the library's, not the page's. Road and field are opaque
    // and write depth. Scenery and text blend, so they need that depth and must come after the sky.
    // The camera is written once for the frame, here: the road, the field and the scenery read the same six
    // floats, and no pass makes its own copy. The position is final by now (the scene module's frame ran first).
    engine.fill_camera();
    this.road?.draw(this.camera, lit);
    this.field?.draw(this.camera, lit);
    this.backdrop?.fillSky(horizonRow, canvas.width, canvas.height, lit?.current().sky ?? null);
    this.backdrop?.drawSkyImage(horizonRow, canvas.width, canvas.height, engine.sky_parallax(), lit);
    this.sky?.draw(engine, horizonRow, canvas.width, canvas.height, lit);
    this.scenery?.draw(this.camera, lit);
    this.glow?.draw();
    this.text?.draw(lit);
  }

  reset(): void {
    this.track?.reset();
  }

  /// The write, through the scenery pass (asset-image.md). The scene-side checks come first,
  /// each with its case in the parentheses: an engine the page moves itself carries no scene
  /// module, so no name has a table to be found in; an unknown name must be loud here, as it is
  /// loud at the load (`SCENE_ASSET`); and a scene without a listed `scenery()` has no sheet to
  /// write into. The pass refuses its own cases, and makes no GL call for any of them.
  setAssetImage(name: string, image: TexImageSource): void {
    if (!this.track) {
      throw sceneError("SCENE_ASSET_IMAGE", "the scene draws an engine the page moves itself");
    }
    const index = this.track.assetIndex(name);
    if (index < 0) throw sceneError("SCENE_ASSET_IMAGE", `no asset named ${name}`);
    if (!this.scenery) throw sceneError("SCENE_ASSET_IMAGE", "the scene lists no scenery()");
    this.scenery.setCellImage(index, image, "SCENE_ASSET_IMAGE", SCENE_ERRORS.SCENE_ASSET_IMAGE);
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
  checkLighting(listed);

  // { alpha: false }: the canvas is opaque. With WebGL's default, the browser composites the canvas's own
  // alpha channel, and a blended layer writes an alpha below 1 there: the page behind shows through.
  // A canvas's context is fixed at its FIRST getContext call. A page that probes the canvas for WebGL
  // support before this must pass the same option.
  const gl = canvas.getContext("webgl", { alpha: false });
  if (!gl) throw sceneError("WEBGL_UNSUPPORTED", "getContext('webgl')");

  return new LayeredScene(gl, engine, listed, track);
}
