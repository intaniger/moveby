// The type test's page (lib-package Phase 2): it imports every export of the installed package and
// uses each one at its own type, so `tsc --noEmit` over it proves the tarball's declarations whole.
// The page never runs.
import {
  CORE_ERRORS,
  ERROR_MESSAGES,
  FIELD_ERRORS,
  type Layer,
  MovebyError,
  type Rgb,
  ROAD_ERRORS,
  type Scene,
  SCENE_ERRORS,
  SCENERY_ERRORS,
  SCENE_MODULE_ERRORS,
  type Track,
  TEXT_ERRORS,
  asset,
  type Asset,
  backdrop,
  createScene,
  field,
  lighting,
  type LoadInputs,
  loadTrack,
  road,
  scenery,
  sky,
  text,
  trackTypes,
} from "@i7r.tech/moveby";

const canvas = document.createElement("canvas");

// The first program's shape, typed end to end.
const records: readonly Asset[] = [asset("tree", { cell: 0, cols: 2, rows: 1, width: 6, height: 3 })];
const inputs: LoadInputs<{ lamp: { start: number } }> = {
  assets: records,
  using: { lamp: { start: 3 } },
};
const track: Track = await loadTrack(new Uint8Array(0), new Uint8Array(0), inputs);

const sheet = document.createElement("canvas");
const ground: Rgb = [0.2, 0.2, 0.2];
const layers: readonly Layer[] = [
  backdrop({ ground: [0, 0, 0], sky: [1, 1, 1] }),
  road(),
  field({ atlas: "/fields.png", textures: { 0: sheet } }),
  sky(),
  scenery({ atlas: "/sprites.png" }),
  text({ atlas: "/glyphs.png" }),
];
// The four forms of the sky: a colour, an image, a URL, and the sky object with either.
const skies: readonly Layer[] = [
  backdrop({ sky: ground }),
  backdrop({ sky: sheet }),
  backdrop({ sky: "/hills.png" }),
  backdrop({ sky: { image: "/hills.png", color: [0, 0, 0], share: 0.4 } }),
  backdrop({ sky: { image: sheet } }),
];
// @ts-expect-error — a sky object needs its image
backdrop({ sky: { color: [0, 0, 0] } });
// @ts-expect-error — the share is a number
backdrop({ sky: { image: sheet, share: "0.5" } });
// The light of a scene: the layer alone, with the page's count of lights, and what it refuses.
const litLayers: readonly Layer[] = [backdrop(), road(), lighting(), lighting({ maxLights: 3 })];
// @ts-expect-error — maxLights is a number
lighting({ maxLights: "3" });
// @ts-expect-error — lighting takes maxLights and nothing else
lighting({ lights: 3 });
const scene: Scene<{ position: number; time: number }> = createScene<{ position: number; time: number }>(
  canvas,
  track,
  layers,
);
scene.draw({ position: 120, time: 0 });
scene.reset();
await scene.ready;
scene.setAssetImage("tree", sheet);
// @ts-expect-error — the name is a string
scene.setAssetImage(0, sheet);
// @ts-expect-error — @internal: the scene's own seam, stripped from the package's declarations
track.assetIndex("tree");

// The error surface: a stable code, its message, and the tables that hold every one.
const fault = new MovebyError("SCENE_ATLAS", "the sheet did not load");
const message: string | undefined = ERROR_MESSAGES[fault.code];
const everyTable: readonly string[][] = [
  Object.keys(CORE_ERRORS),
  Object.keys(SCENE_ERRORS),
  Object.keys(ROAD_ERRORS),
  Object.keys(FIELD_ERRORS),
  Object.keys(SCENERY_ERRORS),
  Object.keys(TEXT_ERRORS),
  Object.keys(SCENE_MODULE_ERRORS),
];

// trackTypes writes a scene's track.d.ts; its host table is the module's own type.
declare const hostTable: Parameters<typeof trackTypes>[0];
const declarations: string = trackTypes(hostTable);

export { declarations, everyTable, ground, litLayers, message, scene, skies, track };
