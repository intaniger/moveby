// scene-module.ts — a scene module: the reader of its host table, the check that it is a scene this
// library can draw, and the gather plan from its `out[]` into the engine's value block
// (scene-wasm-handoff, decisions 63–77).
//
// A scene is a moveby-lang program. The language compiles it to one WebAssembly module. A custom
// section `moveby.host` in that module — the host table, version 2 — names every input, every value
// and every object. This file is the library's OWN reader of that section (decision 72): nothing here
// imports the language, and a page never loads its compiler.
//
//   BUILD   scene.moveby ─moveby build─► scene.wasm ─► [custom section moveby.host]
//                                                        │ readHostTable
//                                                        ▼
//   LOAD                                  HostTable ──checkScene──► GatherPlan ─► the engine's
//                                                                               value block
//
// The two orders differ. `out[]` follows the source text. The engine's block has a fixed order:
//
//   block   [camera_x, camera_y][width, height × A][object record 9 × O][label record 9 × L][light]
//   map     the `out[]` index of each block slot, or −1 where no leaf feeds it
//
// The light slice (light-sources.md) is last, so no offset before it moves: the ambient colour, the sky
// colour, then one record per `light()` object.

import type { Engine } from "@repo/wasm-engine";
import { MovebyError } from "./errors";

/// The scene module's codes: its host table, its objects, its assets, its inputs and its values.
/// Each fault names its leaf path, object, asset or input in the parentheses.
export const SCENE_MODULE_ERRORS = {
  SCENE_HOST:
    "The scene module is not one this library reads: it has no moveby.host section of version 2, or that section is malformed. Build it again.",
  SCENE_POSITION: "The scene declares no dynamic input named position.",
  SCENE_KIND:
    'An object\'s kind is not image(<asset>), text("<string>") or light(), or its arguments are not what the kind takes: one asset, one string, or none.',
  SCENE_PROPERTY: "An object does not declare exactly the properties its kind takes.",
  SCENE_NAME: "An out field of the scene is not one the library reads: camera_x, camera_y, ambient_r, ambient_g, ambient_b, sky_r, sky_g or sky_b.",
  SCENE_ASSET:
    "An image does not bind an asset of the scene's moveby.asset group, or the page's asset records do not fit the scene.",
  SCENE_TRACK:
    "The track file and the scene do not fit: the track holds placed rows of its own, or it lacks the atlas grid or the font that the scene needs. Build the track again beside the scene.",
  SCENE_USING: "A using input of the scene gets no value at load, or one that is not a finite number.",
  SCENE_DYNAMIC: "A dynamic input is missing from the draw call, or is not a finite number.",
  SCENE_VALUE:
    "A value from the scene is out of range: not finite, a size, a radius or a glow below 0, an alpha, a pivot part or a colour part outside 0 to 1, or a cone outside 0 to pi. It is never clamped: the frame is rejected as a whole.",
} as const;

function sceneError(code: keyof typeof SCENE_MODULE_ERRORS, detail: string): MovebyError {
  return new MovebyError(code, `${SCENE_MODULE_ERRORS[code]} (${detail})`);
}

// ── The host table ───────────────────────────────────────────────────────────────
// The binary form is the comment above `encodeHostTable` in the language's `src/wasm.ts`. `u` is an
// unsigned LEB128, `str` is `u` bytes of UTF-8 after a `u` length, `f32` is four little-endian bytes.
//
//   table    = version:u  dynamic:vec(str)  using:vec(str)  outOffset:u  leaves:vec(str)
//              objects:vec(object)  blocks:vec(block)  flags:u  [countsOffset:u]
//   object   = name:str  firstLeaf:u  leafCount:u  kind
//   kind     = 0x01 name:str  id:u  args:vec(arg)
//   arg      = 0x00 f32   a number literal
//            | 0x01 str   a string literal
//            | 0x02 slot:u   the f32 in memory word `slot`
//   vec(x)   = count:u, then count × x

/** The custom section's name. */
export const HOST_SECTION = "moveby.host";
/** The one binary form this reader reads. Version 2 keeps one kind form: every kind is a call. */
const HOST_VERSION = 2;

const KIND_CALL = 0x01;
const ARG_NUMBER = 0x00;
const ARG_STRING = 0x01;
const ARG_SLOT = 0x02;

/// One argument of an object's kind. A slot names a memory word: a using input of `in[]`, or a word
/// that `$init` computed for a `with` expression. The host table carries no path for it.
export type HostArgument =
  | { readonly kind: "literal"; readonly value: number | string }
  | { readonly kind: "using"; readonly slot: number };

/// One object of the host table. Its leaves are `leaves[firstLeaf .. firstLeaf + leafCount)`. Key the
/// kind by `name`, never by `id`: the id is the name's place in this program's sorted kind names.
export interface HostObject {
  readonly name: string;
  readonly firstLeaf: number;
  readonly leafCount: number;
  readonly kind: {
    readonly name: string;
    readonly id: number;
    readonly args: readonly HostArgument[];
  };
}

/// The custom section `moveby.host`, read. The library keeps what it draws from: the `delta` block
/// entries and the debug counters are read past.
export interface HostTable {
  readonly version: number;
  /// The dynamic input paths, in `$fill` argument order.
  readonly dynamic: readonly string[];
  /// The using input paths, in `$init` argument order.
  readonly using: readonly string[];
  /// The byte offset of `out[]` in the module's memory.
  readonly outOffset: number;
  /// Each leaf's path in `out[]` order: a field's name, or `object.property`.
  readonly leaves: readonly string[];
  readonly objects: readonly HostObject[];
}

/**
 * Read the host table from the bytes of its custom section: what
 * `WebAssembly.Module.customSections(module, HOST_SECTION)` hands back, wrapped in a `Uint8Array`.
 * A malformed stream or another version is `SCENE_HOST`: a module is loaded from bytes the page
 * fetched, so every read is bounded.
 */
export function readHostTable(section: Uint8Array): HostTable {
  const view = new DataView(section.buffer, section.byteOffset, section.byteLength);
  const utf8 = new TextDecoder();
  let at = 0;

  const malformed = (detail: string): never => {
    throw sceneError("SCENE_HOST", detail);
  };
  const byte = (): number => {
    if (at >= section.length) malformed("the host table ends early");
    return section[at++]!;
  };
  const u32 = (): number => {
    let result = 0;
    let shift = 0;
    for (;;) {
      const b = byte();
      result |= (b & 0x7f) << shift;
      if ((b & 0x80) === 0) return result >>> 0;
      shift += 7;
      if (shift > 28) malformed("the host table holds an over-long integer");
    }
  };
  const str = (): string => {
    const length = u32();
    if (at + length > section.length) malformed("the host table ends early");
    const text = utf8.decode(section.subarray(at, at + length));
    at += length;
    return text;
  };
  const f32 = (): number => {
    if (at + 4 > section.length) malformed("the host table ends early");
    const value = view.getFloat32(at, true);
    at += 4;
    return value;
  };
  const vec = <T>(read: () => T): T[] => {
    const items: T[] = [];
    for (let n = u32(); n > 0; n--) items.push(read());
    return items;
  };
  const argument = (): HostArgument => {
    const tag = byte();
    if (tag === ARG_NUMBER) return { kind: "literal", value: f32() };
    if (tag === ARG_STRING) return { kind: "literal", value: str() };
    if (tag === ARG_SLOT) return { kind: "using", slot: u32() };
    return malformed(`the host table holds an unknown argument tag 0x${tag.toString(16)}`);
  };
  const object = (): HostObject => {
    const name = str();
    const firstLeaf = u32();
    const leafCount = u32();
    const tag = byte();
    if (tag !== KIND_CALL) malformed(`the host table holds an unknown kind tag 0x${tag.toString(16)}`);
    const kindName = str();
    const id = u32();
    const args = vec(argument);
    return { name, firstLeaf, leafCount, kind: { name: kindName, id, args } };
  };

  const version = u32();
  if (version !== HOST_VERSION) {
    malformed(`the host table has version ${version}, this reader reads ${HOST_VERSION}`);
  }
  const dynamic = vec(str);
  const using = vec(str);
  const outOffset = u32();
  const leaves = vec(str);
  const objects = vec(object);
  // blocks:vec(block), block = when:u fields:vec(field), field = name:str snap:u. The library
  // reads past them: `delta` is the module's own state.
  for (let n = u32(); n > 0; n--) {
    u32();
    for (let m = u32(); m > 0; m--) {
      str();
      u32();
    }
  }
  // flags bit 0 says the module is a debug build. Only then countsOffset:u follows.
  if (u32() & 1) u32();
  if (at !== section.length) malformed("the host table holds trailing bytes");
  return { version, dynamic, using, outOffset, leaves, objects };
}

// ── The check and the gather plan ────────────────────────────────────────────────

/// The properties an `image` takes, in the engine's record order (decision 74). The pivot
/// (`origin_x`, `origin_y`) rides the record: it is a value of each frame (decision 75).
// Exported for the package's agent-file generator (`packages/moveby/scripts/llms.ts`), which lists
// them in the full text it writes (llms-txt.md). The entry does not re-export them: they are the
// check's own vocabulary, not API.
export const IMAGE_PROPERTIES = ["x", "y", "z", "yaw", "pitch", "roll", "scale", "origin_x", "origin_y"];
/// The properties a `text` takes, in the engine's record order. The colour rides the record too.
export const LABEL_PROPERTIES = ["x", "y", "z", "yaw", "height", "alpha", "color_r", "color_g", "color_b"];
/// The two `out` fields the library reads for the camera, in the camera slots' order. An absent one leaves
/// the camera's default seat.
export const CAMERA_FIELDS = ["camera_x", "camera_y"];
/** The engine's camera slots at the head of the block (`VALUES_CAMERA_SLOTS`, `base/consts.rs`). */
const CAMERA_SLOTS = CAMERA_FIELDS.length;
/** The values of one asset in the block: its `width` and `height`. */
const ASSET_SLOTS = 2;
/// The using group the library reserves for assets (decision 65). A leaf `moveby.asset.<name>` holds
/// the index of the page's asset record of that name.
const ASSET_GROUP = "moveby.asset.";
/// The six `out` fields of the light (light-sources.md): the ambient colour of the road, the ground, the
/// cards and the labels, and the colour of the sky. A list of their own, apart from `CAMERA_FIELDS`: that
/// list's length is `CAMERA_SLOTS`, and a longer list would move every record of the block.
export const AMBIENT_FIELDS = ["ambient_r", "ambient_g", "ambient_b"];
export const SKY_FIELDS = ["sky_r", "sky_g", "sky_b"];
/** The slots of the light slice ahead of its light records: the ambient colour, then the sky colour. */
const LIGHT_SLOTS = AMBIENT_FIELDS.length + SKY_FIELDS.length;
/// The properties a `light` takes, in the engine's record order (light-sources.md): its place, how far
/// it reaches, its colour, and the radius of its visible halo.
export const LAMP_PROPERTIES = ["x", "y", "z", "radius", "color_r", "color_g", "color_b", "glow"];
/// The three that make a light a beam: its aim, and the angle from the aim to the beam's edge. A light
/// declares all of them or none.
export const AIM_PROPERTIES = ["yaw", "pitch", "cone"];
const BEAM_PROPERTIES = [...LAMP_PROPERTIES, ...AIM_PROPERTIES];
/** The slots of one light's record in the block (`LIGHT_RECORD_SLOTS`, `layers/light.rs`). The three a lamp does not fill hold 0: no leaf feeds them. */
const LIGHT_RECORD = BEAM_PROPERTIES.length;

/// One placed object of the scene (its kind is `image`): its name, and the memory word that holds
/// its asset index after `$init`. The word is the kind argument's slot.
export interface SceneObject {
  readonly name: string;
  readonly assetSlot: number;
}

/// One placed label of the scene (its kind is `text`): its name and its text, the one string
/// argument of its kind.
export interface SceneLabel {
  readonly name: string;
  readonly text: string;
}

/// One light of the scene (its kind is `light`): its name, and whether it is a beam or a lamp. Its record
/// follows the order of the scene.
export interface SceneLight {
  readonly name: string;
  readonly beam: boolean;
}

/**
 * A host table that passed `checkScene`: what the load and the frame read. The objects and the
 * labels are in `out[]` order, which is the engine's record order (decision 76).
 */
export interface GatherPlan {
  readonly dynamic: readonly string[];
  readonly using: readonly string[];
  /// The assets the scene binds, in the engine's asset-table order. An object's asset index is a
  /// position in this list.
  readonly assets: readonly string[];
  readonly objects: readonly SceneObject[];
  readonly labels: readonly SceneLabel[];
  /// The scene's lights, in `out[]` order, which is the engine's record order.
  readonly lights: readonly SceneLight[];
  /// Whether the block ends with the light slice: the scene writes a light value, and the engine must
  /// hold its light layer.
  readonly lighting: boolean;
  /// For each slot of the engine's value block, the `out[]` index the frame gathers from. −1 where
  /// no leaf feeds the slot: an asset's size, a camera field the scene does not declare, a colour the
  /// scene writes none of, or the aim slots of a lamp.
  readonly map: Int32Array;
}

/**
 * Check that a host table is a scene this library can draw, and make its gather plan. One pure
 * function of the table (decision 9): `loadTrack` runs it on a module, and `moveby build` runs it on
 * the manifest to name each fault `file:line`. The first fault in reading order wins: the version,
 * then `position`, then `out[]` in order (each object's kind, its arguments, its properties; each
 * other field's name).
 */
export function checkScene(table: HostTable): GatherPlan {
  const { dynamic, using, leaves, objects } = table;
  if (table.version !== HOST_VERSION) {
    throw sceneError("SCENE_HOST", `version ${table.version}, this reader reads ${HOST_VERSION}`);
  }
  if (!dynamic.includes("position")) {
    throw sceneError("SCENE_POSITION", `dynamic { ${dynamic.join(", ")} }`);
  }
  checkRanges(objects, leaves.length);
  const assets = planAssets(dynamic.length, using);
  const rows = readRows(table, assets);
  return {
    dynamic,
    using,
    assets: assets.names,
    objects: rows.objects,
    labels: rows.labels,
    lights: rows.lights,
    lighting: rows.lighting,
    map: gatherMap(assets.names.length, rows),
  };
}

/// The objects cover `out[]` in ascending, disjoint ranges. The language's writer makes them so. A
/// table from other bytes gets its code here, not a wrong index later.
function checkRanges(objects: readonly HostObject[], leafCount: number): void {
  let end = 0;
  for (const object of objects) {
    if (object.firstLeaf < end || object.leafCount > leafCount - object.firstLeaf) {
      throw sceneError("SCENE_HOST", `${object.name} does not cover a range of its own in out[]`);
    }
    end = object.firstLeaf + object.leafCount;
  }
}

/// The scene's assets: every `moveby.asset.<name>` leaf of `using`, in that order. The library gives
/// each such leaf its position as its `$init` value, so an `image` argument's word holds it.
interface SceneAssets {
  readonly names: string[];
  /// For each `using` leaf: its asset index, or −1 when it is no asset.
  readonly indexOfUsing: Int32Array;
  /// The number of dynamic inputs: `in[]` holds them first, then the using inputs.
  readonly dynamicCount: number;
}

function planAssets(dynamicCount: number, using: readonly string[]): SceneAssets {
  const names: string[] = [];
  const indexOfUsing = new Int32Array(using.length).fill(-1);
  using.forEach((path, i) => {
    if (path.startsWith(ASSET_GROUP)) {
      indexOfUsing[i] = names.length;
      names.push(path.slice(ASSET_GROUP.length));
    }
  });
  return { names, indexOfUsing, dynamicCount };
}

/// The rows of the block, each with the `out[]` index of its values, in `out[]` order.
interface SceneRows {
  /// The `out[]` index of `camera_x` and of `camera_y`, or −1 when the scene does not declare one.
  readonly cameraLeaf: readonly number[];
  readonly objects: readonly SceneObject[];
  readonly objectLeaves: readonly (readonly number[])[];
  readonly labels: readonly SceneLabel[];
  readonly labelLeaves: readonly (readonly number[])[];
  /// The scene's lights, and the `out[]` index of each of a light's properties, in its record order.
  readonly lights: readonly SceneLight[];
  readonly lightLeaves: readonly (readonly number[])[];
  /// The `out[]` index feeding each of the light slice's colour slots: the ambient colour, then the sky
  /// colour. −1 where no leaf feeds one.
  readonly lightLeaf: readonly number[];
  /// The scene writes a light value: the block ends with the light slice, and the engine must hold its
  /// light layer.
  readonly lighting: boolean;
}

/// Walk `out[]`: an object where one starts, else one field.
function readRows(table: HostTable, assets: SceneAssets): SceneRows {
  const { leaves, objects } = table;
  const cameraLeaf: number[] = [-1, -1];
  const lightLeaf: number[] = new Array<number>(LIGHT_SLOTS).fill(-1);
  const sceneObjects: SceneObject[] = [];
  const objectLeaves: number[][] = [];
  const labels: SceneLabel[] = [];
  const labelLeaves: number[][] = [];
  const lights: SceneLight[] = [];
  const lightLeaves: number[][] = [];
  let leaf = 0;
  let next = 0;
  while (leaf < leaves.length) {
    const object = objects[next];
    if (object && object.firstLeaf === leaf) {
      if (object.kind.name === "image") {
        sceneObjects.push(sceneImage(object, assets));
        objectLeaves.push(propertyLeaves(object, leaves, IMAGE_PROPERTIES));
      } else if (object.kind.name === "text") {
        labels.push(sceneLabel(object));
        labelLeaves.push(propertyLeaves(object, leaves, LABEL_PROPERTIES));
      } else if (object.kind.name === "light") {
        const light = sceneLight(object, leaves);
        lights.push(light);
        lightLeaves.push(propertyLeaves(object, leaves, light.beam ? BEAM_PROPERTIES : LAMP_PROPERTIES));
      } else {
        throw sceneError("SCENE_KIND", `${object.name}: ${object.kind.name}`);
      }
      leaf += object.leafCount;
      next++;
    } else {
      readField(leaves[leaf]!, leaf, cameraLeaf, lightLeaf);
      leaf++;
    }
  }
  return {
    cameraLeaf,
    objects: sceneObjects,
    objectLeaves,
    labels,
    labelLeaves,
    lights,
    lightLeaves,
    lightLeaf,
    lighting: lights.length > 0 || lightLeaf.some((leaf) => leaf >= 0),
  };
}

/// A `light` takes no argument: its properties say everything (light-sources.md). With `yaw`, `pitch` and
/// `cone` it is a beam, with none of them a lamp. A part of the three is neither.
function sceneLight(object: HostObject, leaves: readonly string[]): SceneLight {
  if (object.kind.args.length !== 0) {
    throw sceneError("SCENE_KIND", `${object.name}: light takes no argument`);
  }
  const aims = leaves
    .slice(object.firstLeaf, object.firstLeaf + object.leafCount)
    .filter((path) => AIM_PROPERTIES.includes(path.slice(object.name.length + 1))).length;
  if (aims !== 0 && aims !== AIM_PROPERTIES.length) {
    throw sceneError(
      "SCENE_PROPERTY",
      `${object.name}: a lamp takes exactly ${LAMP_PROPERTIES.join(", ")}; a beam takes exactly ${BEAM_PROPERTIES.join(", ")}`,
    );
  }
  return { name: object.name, beam: aims !== 0 };
}

/// One `out` field: a camera value, or one of the light's six colours. Anything else is `SCENE_NAME`.
function readField(name: string, leaf: number, cameraLeaf: number[], lightLeaf: number[]): void {
  const cameraAt = CAMERA_FIELDS.indexOf(name);
  const ambientAt = AMBIENT_FIELDS.indexOf(name);
  const skyAt = SKY_FIELDS.indexOf(name);
  if (cameraAt < 0 && ambientAt < 0 && skyAt < 0) throw sceneError("SCENE_NAME", name);
  if (cameraAt >= 0) cameraLeaf[cameraAt] = leaf;
  // The sky colour follows the ambient colour where the scene writes none (decision 120): the gather
  // feeds an absent `sky_*` from its `ambient_*` leaf. A written `sky_*` stands alone, whichever of the
  // two the source lists first: a sky slot that already has its own leaf is not fed again.
  if (ambientAt >= 0) {
    lightLeaf[ambientAt] = leaf;
    if (lightLeaf[AMBIENT_FIELDS.length + ambientAt] === -1) {
      lightLeaf[AMBIENT_FIELDS.length + ambientAt] = leaf;
    }
  }
  if (skyAt >= 0) lightLeaf[AMBIENT_FIELDS.length + skyAt] = leaf;
}

/// An `image` takes one argument: a memory word of the using range that belongs to a leaf of
/// `moveby.asset` (decision 5). Decide by the word's number, never by a path: a `with` expression
/// leaves no path in the table. A literal and a computed word (one past the using range) are
/// `SCENE_ASSET`.
function sceneImage(object: HostObject, assets: SceneAssets): SceneObject {
  const [argument] = object.kind.args;
  if (object.kind.args.length !== 1 || !argument) {
    throw sceneError("SCENE_KIND", `${object.name}: image takes one argument`);
  }
  // The word the argument names, or −1 for a literal. `in[]` holds the dynamic inputs first.
  const slot = argument.kind === "using" ? argument.slot : -1;
  const usingIndex = slot - assets.dynamicCount;
  const inUsingRange = usingIndex >= 0 && usingIndex < assets.indexOfUsing.length;
  if (!inUsingRange || assets.indexOfUsing[usingIndex]! < 0) {
    throw sceneError("SCENE_ASSET", `${object.name}: image takes an asset of the ${ASSET_GROUP}* group`);
  }
  return { name: object.name, assetSlot: slot };
}

/// A `text` takes one argument, a string (decision 70).
function sceneLabel(object: HostObject): SceneLabel {
  const [argument] = object.kind.args;
  if (
    object.kind.args.length !== 1 ||
    argument?.kind !== "literal" ||
    typeof argument.value !== "string"
  ) {
    throw sceneError("SCENE_KIND", `${object.name}: text takes one string argument`);
  }
  return { name: object.name, text: argument.value };
}

/// The `out[]` index of each of `properties`, in the list's order. An object's leaves sit in any
/// order. A leaf's property is its path after `name.`: an object name can hold a dot (`a.board.z`).
function propertyLeaves(
  object: HostObject,
  leaves: readonly string[],
  properties: readonly string[],
): number[] {
  const found = new Array<number>(properties.length).fill(-1);
  for (let i = 0; i < object.leafCount; i++) {
    const leaf = object.firstLeaf + i;
    const at = properties.indexOf(leaves[leaf]!.slice(object.name.length + 1));
    if (at < 0 || found[at]! >= 0) {
      throw sceneError(
        "SCENE_PROPERTY",
        `${leaves[leaf]}: ${object.name} takes exactly ${properties.join(", ")}`,
      );
    }
    found[at] = leaf;
  }
  const missing = found.indexOf(-1);
  if (missing >= 0) {
    throw sceneError("SCENE_PROPERTY", `${object.name}: ${properties[missing]} is missing`);
  }
  return found;
}

/// The block's slots, each with the leaf that feeds it: the camera, then room for the assets' sizes
/// (no leaf feeds them), then each object's record, then each label's, then the light slice — its six
/// colours, then one record per light.
function gatherMap(assetCount: number, rows: SceneRows): Int32Array {
  const objectBase = CAMERA_SLOTS + assetCount * ASSET_SLOTS;
  const labelBase = objectBase + rows.objectLeaves.length * IMAGE_PROPERTIES.length;
  const lightBase = labelBase + rows.labelLeaves.length * LABEL_PROPERTIES.length;
  const recordBase = lightBase + LIGHT_SLOTS;
  const lightSlots = rows.lighting ? LIGHT_SLOTS + rows.lights.length * LIGHT_RECORD : 0;
  const map = new Int32Array(lightBase + lightSlots).fill(-1);
  rows.cameraLeaf.forEach((leaf, slot) => {
    if (leaf >= 0) map[slot] = leaf;
  });
  // Each record's leaves are in its property order. An object's or a label's record is as long as its
  // list; a light's is `LIGHT_RECORD` long, and its last slots hold what the block started with: 0.
  for (const [base, length, records] of [
    [objectBase, IMAGE_PROPERTIES.length, rows.objectLeaves],
    [labelBase, LABEL_PROPERTIES.length, rows.labelLeaves],
    [recordBase, LIGHT_RECORD, rows.lightLeaves],
  ] as const) {
    records.forEach((leaves, i) => {
      leaves.forEach((leaf, p) => {
        map[base + i * length + p] = leaf;
      });
    });
  }
  // The light's colours. A slot no leaf feeds keeps what the block started with: the full colour, 1.
  rows.lightLeaf.forEach((leaf, slot) => {
    if (leaf >= 0) map[lightBase + slot] = leaf;
  });
  return map;
}

// ── The page's side: assets, the load, the frame ────────────────────────────────

/** One asset record, as `asset()` makes it: the page's data for a look the scene binds by name. */
export interface Asset {
  /** The name the scene binds: the leaf `moveby.asset.<name>`. */
  readonly name: string;
  /** The atlas cell at the block's top-left. */
  readonly cell: number;
  /** The block's span in cells. Each is 1 by default (decision 41's defaults). */
  readonly cols: number;
  readonly rows: number;
  /** Metres, before the object's `scale`. */
  readonly width: number;
  readonly height: number;
}

/**
 * One asset record for `loadTrack`. The library reads a record once, at load (decision 77): its cell
 * and its span go to the engine's asset table, its size to the value block. To swap a cell, declare
 * two assets and two objects, and hide one object with `scale = 0`. To change a cell's IMAGE while
 * the page runs, `scene.setAssetImage(name, image)` writes it into the block; give the record the
 * image's shape, so the write does not stretch it onto the card.
 */
export function asset(
  name: string,
  look: { cell: number; cols?: number; rows?: number; width: number; height: number },
): Asset {
  return {
    name,
    cell: look.cell,
    cols: look.cols ?? 1,
    rows: look.rows ?? 1,
    width: look.width,
    height: look.height,
  };
}

/// The scene module's four exports, as the host contract names them (`loading-the-module.md`).
interface SceneModule {
  readonly $memory: WebAssembly.Memory;
  readonly $init: (...using: number[]) => void;
  readonly $fill: (...dynamic: number[]) => void;
  readonly $reset: () => void;
}

/// The engine's module, loaded and inited once (decision 49). This repository's workspace build is
/// wasm-pack's `bundler` target: the module needs no init, and it has no default export. The
/// published package's build swaps the import for the prebuilt `web`-target glue, whose default
/// export `init` must resolve before its kinds work — the glue fetches the `.wasm` beside its own
/// file, so no URL is computed here.
let engineModule: Promise<typeof import("@repo/wasm-engine")> | null = null;

function engineReady(): Promise<typeof import("@repo/wasm-engine")> {
  engineModule ??= import("@repo/wasm-engine").then((module) => {
    const start = (module as unknown as { default?: () => Promise<unknown> }).default;
    return start ? start().then(() => module) : module;
  });
  return engineModule;
}

/**
 * `$fill` with its arguments listed by count. A spread, or `apply`, builds an argument list on each
 * call. A scene of more than eight dynamic inputs takes `apply` (the corpus's scenes have two).
 */
const FILL_BY_ARITY: ReadonlyArray<(fill: (...values: number[]) => void, values: ArrayLike<number>) => void> = [
  (fill) => fill(),
  (fill, v) => fill(v[0]!),
  (fill, v) => fill(v[0]!, v[1]!),
  (fill, v) => fill(v[0]!, v[1]!, v[2]!),
  (fill, v) => fill(v[0]!, v[1]!, v[2]!, v[3]!),
  (fill, v) => fill(v[0]!, v[1]!, v[2]!, v[3]!, v[4]!),
  (fill, v) => fill(v[0]!, v[1]!, v[2]!, v[3]!, v[4]!, v[5]!),
  (fill, v) => fill(v[0]!, v[1]!, v[2]!, v[3]!, v[4]!, v[5]!, v[6]!),
  (fill, v) => fill(v[0]!, v[1]!, v[2]!, v[3]!, v[4]!, v[5]!, v[6]!, v[7]!),
];
const FILL_MANY = (fill: (...values: number[]) => void, values: ArrayLike<number>): void =>
  Reflect.apply(fill, undefined, values);

/// The value at a dotted path of a nested object: `{ a: { b: 2 } }` at `a.b` is 2. It allocates
/// nothing: the path's keys were split once, at load.
function readPath(values: object, keys: readonly string[]): unknown {
  let value: unknown = values;
  for (let i = 0; i < keys.length; i++) {
    if (typeof value !== "object" || value === null) return undefined;
    value = (value as Record<string, unknown>)[keys[i]!];
  }
  return value;
}

function isNumber(value: unknown): value is number {
  return typeof value === "number" && Number.isFinite(value);
}

/// The records of the assets the scene binds, in the engine's asset-table order (the order of
/// `names`, which is the order the library numbers them). A bound name with no record, or two
/// records of one name, is `SCENE_ASSET`. A record of a name the scene does not bind is ignored. A
/// record's numbers must be finite and its size not below 0 (`SCENE_VALUE`), and its cell and block
/// whole, positive cells (`SCENE_ASSET`).
function bindAssets(names: readonly string[], records: readonly Asset[] | undefined): Asset[] {
  const byName = new Map<string, Asset>();
  for (const record of records ?? []) {
    if (byName.has(record.name)) throw sceneError("SCENE_ASSET", `two records named ${record.name}`);
    byName.set(record.name, record);
  }
  return names.map((name) => {
    const record = byName.get(name);
    if (!record) throw sceneError("SCENE_ASSET", `no record for ${name}`);
    const { cell, cols, rows, width, height } = record;
    if (![cell, cols, rows, width, height].every(Number.isFinite)) {
      throw sceneError("SCENE_VALUE", `asset ${name} holds a value that is not finite`);
    }
    if (width < 0 || height < 0) {
      throw sceneError("SCENE_VALUE", `asset ${name}: a size below 0 (${width} × ${height})`);
    }
    if (![cell, cols, rows].every((n) => Number.isInteger(n)) || cols < 1 || rows < 1) {
      throw sceneError(
        "SCENE_ASSET",
        `${name}: cell ${cell} with a block of ${cols} × ${rows} is not whole cells`,
      );
    }
    return record;
  });
}

/// The `$init` arguments: each asset leaf its index, and every other using leaf the page's value by
/// path. A missing value, or one that is not a finite number, is `SCENE_USING`.
function usingValues(paths: readonly string[], using: object | undefined): number[] {
  const values: number[] = [];
  let asset = 0;
  for (const path of paths) {
    if (path.startsWith(ASSET_GROUP)) {
      values.push(asset++);
    } else {
      const value = readPath(using ?? {}, path.split("."));
      if (!isNumber(value)) throw sceneError("SCENE_USING", path);
      values.push(value);
    }
  }
  return values;
}

/** What `loadTrack` takes beside the two files. */
export interface LoadInputs<Using extends object = object> {
  /** The asset records: one for each name the scene binds. A record of a name it does not bind is ignored. */
  readonly assets?: readonly Asset[];
  /** Every using input outside `moveby.asset`, by path: `{ lamp: { start: 3 } }` for `lamp.start`. */
  readonly using?: Using;
  /**
   * How far ahead the road draws, in metres (view-distance.md). The page's value wins over the
   * track's own (`viewDistance` in `road.json`); when neither sets one, the library draws to 200.
   * A value that is not a number above 0 rejects the load with `VIEW_DISTANCE`, and nothing is built.
   */
  readonly viewDistance?: number;
}

/**
 * A track with its scene module: what `loadTrack` gives a page. The engine draws the track; the
 * module computes each frame's values. `createScene(canvas, track, layers)` builds a scene over it
 * whose `draw(dynamic)` runs this class's `draw`, then the passes. The engine is public for a page
 * that draws with its own passes.
 */
export class Track {
  readonly engine: Engine;
  private readonly scene: SceneModule;
  private readonly plan: GatherPlan;
  private readonly leaves: readonly string[];
  /** The module's `out[]`, one f32 per leaf. Read only: it is the module's memo too. */
  private readonly out: Float32Array;
  /** Each asset's width and height, read from its record once (decision 77). */
  private readonly sizes: Float32Array;
  /** The frame's dynamic inputs, in `$fill` argument order. */
  private readonly inputs: Float64Array;
  private readonly dynamicKeys: readonly (readonly string[])[];
  private readonly fillWith: (fill: (...values: number[]) => void, values: ArrayLike<number>) => void;
  /** Where `position` sits among the dynamic inputs. */
  private readonly positionAt: number;

  constructor(
    engine: Engine,
    scene: SceneModule,
    table: HostTable,
    plan: GatherPlan,
    records: readonly Asset[],
    out: Float32Array,
  ) {
    this.engine = engine;
    this.scene = scene;
    this.plan = plan;
    this.leaves = table.leaves;
    this.out = out;
    this.sizes = Float32Array.from(records.flatMap((record) => [record.width, record.height]));
    this.inputs = new Float64Array(plan.dynamic.length);
    this.dynamicKeys = plan.dynamic.map((path) => path.split("."));
    this.fillWith = FILL_BY_ARITY[plan.dynamic.length] ?? FILL_MANY;
    this.positionAt = plan.dynamic.indexOf("position");
  }

  /**
   * One frame of the scene module (decision 11): read each dynamic input once by its path, call
   * `$fill`, gather `out[]` into the engine's staging block, commit, then seek. A missing input, or
   * one that is not a finite number, is `SCENE_DYNAMIC`. A value the engine refuses — a NaN, a size,
   * a radius or a glow below 0, an alpha, a pivot part or a colour part outside 0 to 1, the camera's
   * too — is
   * `SCENE_VALUE` with its leaf path, and the frame changes nothing. Nothing here allocates except
   * the staging view, which each engine call of its kind makes. No reference to the page's records.
   */
  draw(dynamic: object): void {
    const paths = this.plan.dynamic;
    for (let i = 0; i < paths.length; i++) {
      const value = readPath(dynamic, this.dynamicKeys[i]!);
      if (!isNumber(value)) throw sceneError("SCENE_DYNAMIC", paths[i]!);
      this.inputs[i] = value;
    }
    this.fillWith(this.scene.$fill, this.inputs);

    // The gather: the module's order into the engine's. A slot no leaf feeds keeps what it holds:
    // an asset's size, the camera's default seat, or a light slot's start value.
    const stage = this.engine.value_view();
    const { map } = this.plan;
    const out = this.out;
    for (let i = 0; i < map.length; i++) {
      const leaf = map[i]!;
      if (leaf >= 0) stage[i] = out[leaf]!;
    }
    for (let i = 0; i < this.sizes.length; i++) stage[CAMERA_SLOTS + i] = this.sizes[i]!;

    const bad = this.engine.commit_value_block();
    if (bad >= 0) throw sceneError("SCENE_VALUE", `${this.pathOf(bad)} is ${stage[bad]}`);
    this.engine.seek(this.inputs[this.positionAt]!);
  }

  /** `$reset` (decision 12): drop every `delta` snapshot, so a replay from the start begins at a rising edge. */
  reset(): void {
    this.scene.$reset();
  }

  /**
   * The index of `name` in the engine's asset table, or −1 when the scene binds no such name.
   * The table is the load's own: the records the page gave, in the order the scene binds them
   * (`GatherPlan.assets`), so an index here is an index for `Engine.asset_cell_rect` and for the
   * pass's write. `@internal` — the scene's `setAssetImage` reads it; a page never calls it, and
   * the package's build strips it from the declarations (`stripInternal`).
   */
  assetIndex(name: string): number {
    return this.plan.assets.indexOf(name);
  }

    /// What a block slot gathers, for a fault's detail: `tree_1.scale`, `camera_x`, `lamp.radius`, or
  /// `tree.width`.
  private pathOf(slot: number): string {
    const leaf = this.plan.map[slot]!;
    if (leaf >= 0) return this.leaves[leaf]!;
    if (slot < CAMERA_SLOTS) return CAMERA_FIELDS[slot]!;
    // A light slot that no leaf feeds holds a legal constant (1 for a colour, 0 for a lamp's aim), so the
    // engine never refuses one: what is left is an asset's size.
    // The asset slots run two per asset: width at an even slot, height at an odd one.
    const asset = Math.floor((slot - CAMERA_SLOTS) / ASSET_SLOTS);
    const size = slot % ASSET_SLOTS === 0 ? "width" : "height";
    return `${this.plan.assets[asset]!}.${size}`;
  }
}

/**
 * Load a track with its scene module (decisions 5, 6 and 10). The module is compiled
 * asynchronously, and its host table is read and checked (`checkScene`). The page's inputs fill the
 * module's using inputs and its asset records. The load calls `$init`, and no `$fill`: the first
 * `scene.draw` is the module's first frame. Each kind argument is read from the module's memory
 * after `$init`, and becomes a row of the engine, with the page's assets. Then the engine is built
 * from the track bytes and the rows together.
 */
export async function loadTrack<Using extends object = object>(
  trackBytes: Uint8Array,
  sceneBytes: Uint8Array<ArrayBuffer>,
  inputs: LoadInputs<Using> = {},
): Promise<Track> {
  // Browsers limit a synchronous compile of a large module: compile, do not `new Module`.
  let module: WebAssembly.Module;
  try {
    module = await WebAssembly.compile(sceneBytes);
  } catch (error) {
    // Bytes that are no WebAssembly at all (a `CompileError`): not a scene module this library reads.
    throw sceneError("SCENE_HOST", error instanceof Error ? error.message : String(error));
  }
  const [section] = WebAssembly.Module.customSections(module, HOST_SECTION);
  if (!section) throw sceneError("SCENE_HOST", "the module has no moveby.host section");
  const table = readHostTable(new Uint8Array(section));
  const plan = checkScene(table);
  const records = bindAssets(plan.assets, inputs.assets);
  const using = usingValues(table.using, inputs.using);

  const { exports } = await WebAssembly.instantiate(module, {});
  const scene = exports as unknown as SceneModule;
  // The rest of the host contract, checked before the first call into the module: its four exports,
  // and `out[]` inside its memory, at a word boundary. The page can load any bytes.
  if (
    !(scene.$memory instanceof WebAssembly.Memory) ||
    typeof scene.$init !== "function" ||
    typeof scene.$fill !== "function" ||
    typeof scene.$reset !== "function"
  ) {
    throw sceneError("SCENE_HOST", "the module does not export $memory, $init, $fill and $reset");
  }
  const { byteLength } = scene.$memory.buffer;
  if (table.outOffset % 4 !== 0 || table.outOffset + 4 * table.leaves.length > byteLength) {
    throw sceneError("SCENE_HOST", `out[] is not inside the module's memory: it starts at byte ${table.outOffset} of ${byteLength}`);
  }
  scene.$init(...using);
  // The asset index of each object is its kind argument's word, which `$init` has written.
  const words = new Float32Array(scene.$memory.buffer);
  const { Engine, Rows } = await engineReady();
  const rows = new Rows();
  // The scene's light value gives the engine its light layer; the page lists `lighting()` for it.
  if (plan.lighting) rows.lighting();
  // Each light is a row: the record follows the order of the scene.
  for (const light of plan.lights) rows.light(light.beam);
  for (const record of records) rows.asset(record.cell, record.cols, record.rows);
  for (const object of plan.objects) rows.image(words[object.assetSlot]!);
  for (const label of plan.labels) rows.text(label.text);

  // The track's atlas must hold every cell block. The engine refuses one too, with a code that names
  // no asset; the query tells which record, so this fault names it.
  const outside = Engine.first_asset_outside_grid(trackBytes, rows);
  if (outside >= 0) {
    const record = records[outside]!;
    throw sceneError(
      "SCENE_ASSET",
      `${record.name}: cell ${record.cell} with a block of ${record.cols} × ${record.rows} is outside the track's atlas`,
    );
  }
  const engine = Engine.from_config_bytes_with_rows(trackBytes, rows, inputs.viewDistance);
  // The memory never grows, so this view of `out[]` stays valid.
  const out = new Float32Array(scene.$memory.buffer, table.outOffset, table.leaves.length);
  return new Track(engine, scene, table, plan, records, out);
}

// ── track.d.ts ──────────────────────────────────────────────────────────────────

/// A path tree: a leaf (a number) is `null`, a group is a record of its parts, in first-seen order.
interface TypeNode {
  [key: string]: TypeNode | null;
}

function typeLines(node: TypeNode, depth: number): string[] {
  const indent = "  ".repeat(depth);
  return Object.entries(node).flatMap(([key, part]) =>
    part === null
      ? [`${indent}${key}: number;`]
      : [`${indent}${key}: {`, ...typeLines(part, depth + 1), `${indent}};`],
  );
}

/// The body of an interface from dotted paths: `camera.x` and `camera.y` become `camera: { x: number; y: number }`.
function interfaceBody(paths: readonly string[]): string[] {
  const root: TypeNode = {};
  for (const path of paths) {
    const keys = path.split(".");
    let node = root;
    for (const key of keys.slice(0, -1)) {
      node[key] ??= {};
      node = node[key] as TypeNode;
    }
    node[keys[keys.length - 1]!] = null;
  }
  return typeLines(root, 1);
}

/**
 * The text of `track.d.ts` for a scene (decision 13): `SceneDynamic`, the argument of
 * `scene.draw`, and `SceneUsing`, the `using` of `loadTrack`. A dotted path becomes a nested type.
 * The assets are not typed here: `asset()` declares them. A pure function of the host table;
 * `moveby build` writes its output.
 */
export function trackTypes(table: HostTable): string {
  const using = table.using.filter((path) => !path.startsWith(ASSET_GROUP));
  return [
    "// Generated by moveby from the scene module. Do not edit: build the scene again.",
    "",
    "/** The dynamic inputs, one number each per frame: `scene.draw(dynamic)`. */",
    "export interface SceneDynamic {",
    ...interfaceBody(table.dynamic),
    "}",
    "",
    "/** The using inputs the page gives once: `loadTrack(trackBytes, sceneBytes, { using })`. An asset is not among them: `asset()` declares it. */",
    "export interface SceneUsing {",
    ...interfaceBody(using),
    "}",
    "",
  ].join("\n");
}
