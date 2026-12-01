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
//   block   [camera_x, camera_y][width, height × A][object record 9 × O][label record 9 × L]
//   map     the `out[]` index of each block slot, or −1 where no leaf feeds it

import { MovebyError } from "./errors";

/// The scene module's codes: its host table, its objects, and its assets. Each fault names its leaf
/// path, object or asset in the parentheses.
export const SCENE_MODULE_ERRORS = {
  SCENE_HOST:
    "The scene module is not one this library reads: it has no moveby.host section of version 2, or that section is malformed. Build it again.",
  SCENE_POSITION: "The scene declares no dynamic input named position.",
  SCENE_KIND:
    'An object\'s kind is not image(<asset>) or text("<string>"), or its arguments are not one asset or one string.',
  SCENE_PROPERTY: "An object does not declare exactly the properties its kind takes.",
  SCENE_NAME: "An out field of the scene is not camera_x or camera_y.",
  SCENE_ASSET:
    "An image does not bind an asset of the scene's moveby.asset group, or the page's asset records do not fit the scene.",
  SCENE_TRACK:
    "The track file and the scene do not fit: the track holds placed rows of its own, or it lacks the atlas grid or the font that the scene needs. Build the track again beside the scene.",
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
const IMAGE_PROPERTIES = ["x", "y", "z", "yaw", "pitch", "roll", "scale", "origin_x", "origin_y"];
/// The properties a `text` takes, in the engine's record order. The colour rides the record too.
const LABEL_PROPERTIES = ["x", "y", "z", "yaw", "height", "alpha", "color_r", "color_g", "color_b"];
/// The two `out` fields the library reads, in the camera slots' order. An absent one leaves the
/// camera's default seat.
const CAMERA_FIELDS = ["camera_x", "camera_y"];
/** The engine's camera slots at the head of the block (`VALUES_CAMERA_SLOTS`, `base/consts.rs`). */
const CAMERA_SLOTS = CAMERA_FIELDS.length;
/** The values of one asset in the block: its `width` and `height`. */
const ASSET_SLOTS = 2;
/// The using group the library reserves for assets (decision 65). A leaf `moveby.asset.<name>` holds
/// the index of the page's asset record of that name.
const ASSET_GROUP = "moveby.asset.";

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
  /// For each slot of the engine's value block, the `out[]` index the frame gathers from. −1 where
  /// no leaf feeds the slot: an asset size, or a camera field the scene does not declare.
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
}

/// Walk `out[]`: an object where one starts, else one field.
function readRows(table: HostTable, assets: SceneAssets): SceneRows {
  const { leaves, objects } = table;
  const cameraLeaf: number[] = [-1, -1];
  const sceneObjects: SceneObject[] = [];
  const objectLeaves: number[][] = [];
  const labels: SceneLabel[] = [];
  const labelLeaves: number[][] = [];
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
      } else {
        throw sceneError("SCENE_KIND", `${object.name}: ${object.kind.name}`);
      }
      leaf += object.leafCount;
      next++;
    } else {
      const at = CAMERA_FIELDS.indexOf(leaves[leaf]!);
      if (at < 0) throw sceneError("SCENE_NAME", leaves[leaf]!);
      cameraLeaf[at] = leaf;
      leaf++;
    }
  }
  return { cameraLeaf, objects: sceneObjects, objectLeaves, labels, labelLeaves };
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
/// (no leaf feeds them), then each object's record, then each label's.
function gatherMap(assetCount: number, rows: SceneRows): Int32Array {
  const objectBase = CAMERA_SLOTS + assetCount * ASSET_SLOTS;
  const labelBase = objectBase + rows.objectLeaves.length * IMAGE_PROPERTIES.length;
  const map = new Int32Array(labelBase + rows.labelLeaves.length * LABEL_PROPERTIES.length).fill(-1);
  rows.cameraLeaf.forEach((leaf, slot) => {
    if (leaf >= 0) map[slot] = leaf;
  });
  // Each record's leaves are in its property order, so a record is as long as that list.
  for (const [base, records] of [[objectBase, rows.objectLeaves], [labelBase, rows.labelLeaves]] as const) {
    records.forEach((leaves, i) => {
      leaves.forEach((leaf, p) => {
        map[base + i * leaves.length + p] = leaf;
      });
    });
  }
  return map;
}
