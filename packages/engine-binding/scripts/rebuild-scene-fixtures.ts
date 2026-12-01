// Rebuild the scene-module fixtures from a checkout of moveby-lang (scene-wasm-handoff Phase 1).
//
//   bun run packages/engine-binding/scripts/rebuild-scene-fixtures.ts [<language checkout>]
//
// The default checkout is ~/works/ride. The script READS that checkout and writes nothing in it: it
// loads the language's TypeScript source by path (bun reads TypeScript with no build), so the
// fixtures come from the commit the checkout is at. It stops when:
//   • the checkout has a modified tracked file under `src/` — the commit would not describe the source;
//   • the runner lacks Object.groupBy (Node 18 and 20 fail so; use Node 22, or bun);
//   • compileSource or toWasm answers ok: false.
// It never runs the language's own build.
//
// The output is tests/fixtures/scene-modules.json. Each fixture is a scene (its files), the host
// section of its module, and — for a scene this library can draw — the language's own value of each
// leaf for each test frame: `loadWasm(bytes).init(using).draw(dynamic)`, on ONE instance, in the
// listed order, with no frame before the first listed one (as the library loads). The language's
// decoder names the leaves; the tests pin this library's reader against them.
//
// The scenes stay shallow: an expression nested about fifty parentheses deep needs a helper file
// that only the language's own build puts in place (known issue B1).

import { execFileSync } from "node:child_process";
import { existsSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";

const language = process.argv[2] ?? join(homedir(), "works", "ride");
const OUTPUT = new URL("../tests/fixtures/scene-modules.json", import.meta.url);
const ROOT = "main.moveby";

function stop(reason: string): never {
  console.error(`rebuild-scene-fixtures: ${reason}`);
  process.exit(1);
}

if (typeof Object.groupBy !== "function") {
  stop("this runner is too old (Node 18 or 20). Use Node 22 or newer, or bun.");
}
if (!existsSync(join(language, "src", "index.ts"))) {
  stop(`no moveby-lang checkout at ${language}. Pass its path as the first argument.`);
}

const git = (...args: string[]): string =>
  execFileSync("git", ["-C", language, ...args], { encoding: "utf8" }).trim();
const commit = git("rev-parse", "--short", "HEAD");
// The guard is as wide as what the script loads: the language's source. A note or a memory file
// edited in the checkout changes no compiled scene.
const modified = git("status", "--porcelain", "--untracked-files=no", "--", "src");
if (modified) stop(`the language checkout has modified files under src/, so commit ${commit} is not its source:\n${modified}`);

const lang = await import(join(language, "src", "index.ts"));

// ── The scenes ──────────────────────────────────────────────────────────────────
// The library reserves the using group `moveby.asset`: it gives each leaf the index of the page's
// asset record of that name. So a fixture's `using` names every OTHER using leaf; the script fills
// the asset leaves with their index, in host-table order.

interface Fixture {
  readonly about: string;
  /** File name → source. `${ROOT}` is the program's own file. */
  readonly files: Readonly<Record<string, string>>;
  /** The using inputs the page gives, by path. */
  readonly using?: Readonly<Record<string, number>>;
  /** The dynamic inputs of each frame, in draw order. Absent for a scene the library refuses. */
  readonly frames?: ReadonlyArray<Record<string, number>>;
}

const ASSET = "using { moveby { asset { tree } } }";
const IMAGE = `
    x = 12, y = 0, z = 20, yaw = 0, pitch = 0, roll = 0, scale = 1,
    origin_x = 0.5, origin_y = 0
}`;
const LABEL = `
    x = 0, y = 6, z = 50, yaw = 0, height = 3, alpha = 1,
    color_r = 1, color_g = 0, color_b = 0
}`;

const FIXTURES: Readonly<Record<string, Fixture>> = {
  // The guide's scene (the integration guide §6), with the pivot and the colour properties. One
  // pivot follows `time`. Two `delta` blocks: the frames depend on the frames before them.
  guide: {
    about: "the integration guide's §6 scene, with origin_x following time and a red label",
    files: {
      [ROOT]: `dynamic { position, time }
${ASSET}

let ramp a b = clamp((position - a) / (b - a), 0, 1)

out field camera_x = 0
out field camera_y = 2

object tree_1 = image(moveby.asset.tree) {
    x = 12, y = 0, z = 20, yaw = 0, pitch = 0, roll = 0,
    scale = 1 + 0.2 sin(7.854 time),
    origin_x = 0.5 + 0.5 sin(time), origin_y = 0
}

object hello = text("HELLO") {
    x = 0, y = 6, z = 50, yaw = 0, alpha = 0,
    height = 3 ramp(20, 35),
    color_r = 1, color_g = 0, color_b = 0
}

WHEN position > 20 { hello.alpha = 1 }
WHEN position > 40 { tree_1.yaw = interpolate delta time: 0..2 -> 0..90 [gentle] }
`,
    },
    // 50 frames, position growing 1.7 m per frame (the integration guide §11's protocol) and time
    // one sixtieth of a second per frame.
    frames: Array.from({ length: 50 }, (_, i) => ({ position: i * 1.7, time: i / 60 })),
  },

  "reverse-order": {
    about: "the properties of an object and of a label in reverse order, and camera_y before camera_x",
    files: {
      [ROOT]: `dynamic { position }
${ASSET}

out field camera_y = 2
out field camera_x = 0

object tree_1 = image(moveby.asset.tree) {
    origin_y = 0, origin_x = 0.5, scale = 1, roll = 0, pitch = 0, yaw = 0, z = 20, y = 0, x = 12
}

object hello = text("HELLO") {
    color_b = 0, color_g = 0, color_r = 1, alpha = 1, height = 3, yaw = 0, z = 50, y = 6, x = 0
}
`,
    },
    frames: [{ position: 0 }, { position: 30 }, { position: 60 }],
  },

  "labels-only": {
    about: "labels and no image, so text is kind id 0: an id is not a name",
    files: {
      [ROOT]: `dynamic { position, time }
out field camera_x = 0

object sign = text("EXIT") {
    x = 2, y = 1, z = 30 - position, yaw = 15, height = 2, alpha = 0.5 + 0.5 sin(time),
    color_r = 1, color_g = 1, color_b = 0
}
`,
    },
    frames: [{ position: 0, time: 0 }, { position: 10, time: 1 }, { position: 40, time: 2 }],
  },

  // An object behind `move … as a`, with an `image` argument that `with` passes through under a new
  // name: a memory word of the using range, so it binds the asset.
  moved: {
    about: "an object behind move … as a, its image argument passed through by with under a new name",
    files: {
      [ROOT]: `dynamic { position }
using { moveby { asset { tree } }, start }

move "./part.moveby" as a with { look = moveby.asset.tree, anchor = start + 100 }

out field camera_x = 0
out field camera_y = 2
`,
      "part.moveby": `dynamic { position }
using { look, anchor }

object board = image(look) {
    x = 3, y = 0, z = anchor - position, yaw = 0, pitch = 0, roll = 0, scale = 1,
    origin_x = 0, origin_y = 1
}
`,
    },
    using: { start: 0 },
    frames: [{ position: 0 }, { position: 50 }, { position: 90 }],
  },

  // The same part, with the asset GROUP passed through: the part names `moveby.asset.tree` itself.
  "moved-group": {
    about: "an object behind move … as a, the asset group passed through by with",
    files: {
      [ROOT]: `dynamic { position }
using { moveby { asset { tree } }, start }

move "./part.moveby" as b with { moveby, anchor = start + 100 }

out field camera_x = 0
out field camera_y = 2
`,
      "part.moveby": `dynamic { position }
using { moveby { asset { tree } }, anchor }

object board = image(moveby.asset.tree) {
    x = 3, y = 0, z = anchor - position, yaw = 0, pitch = 0, roll = 0, scale = 1,
    origin_x = 0.5, origin_y = 0
}
`,
    },
    using: { start: 0 },
    frames: [{ position: 0 }, { position: 50 }, { position: 90 }],
  },

  // Nested input groups: `camera.x` is a dynamic input, `lamp.start` a using one. The library reads
  // each by its path, and `track.d.ts` types them as nested objects.
  "nested-inputs": {
    about: "a dynamic group (camera.x) and a using group (lamp.start)",
    files: {
      [ROOT]: `dynamic { position, camera { x } }
using { moveby { asset { tree } }, lamp { start } }

out field camera_x = camera.x

object tree_1 = image(moveby.asset.tree) {
    x = lamp.start, y = 0, z = 20, yaw = 0, pitch = 0, roll = 0, scale = 1,
    origin_x = 0.5, origin_y = 0
}
`,
    },
    using: { "lamp.start": 3 },
    frames: [
      { position: 0, camera: { x: 0.25 } },
      { position: 12, camera: { x: -1 } },
      { position: 60, camera: { x: 2 } },
    ],
  },

  // One input steers the faults: frame `fault` 0 puts 0 / 0 in `x`, 1 a scale of −1, 2 an origin_x
  // of 1.5, 3 a color_r of −0.5. Any other value is a good frame.
  faults: {
    about: "fault 0: x = 0 / 0; fault 1: scale −1; fault 2: origin_x 1.5; fault 3: color_r −0.5",
    files: {
      [ROOT]: `dynamic { position, fault }
${ASSET}

out field camera_x = 0
out field camera_y = 2

object tree_1 = image(moveby.asset.tree) {
    x = 20 * (fault / fault), y = 0, z = 20, yaw = 0, pitch = 0, roll = 0,
    scale = 1 - 2 * (fault == 1),
    origin_x = 0.5 + (fault == 2), origin_y = 0
}

object hello = text("HELLO") {
    x = 0, y = 6, z = 50, yaw = 0, height = 3, alpha = 1,
    color_r = 0 - 0.5 * (fault == 3), color_g = 0, color_b = 0
}
`,
    },
    frames: [
      { position: 0, fault: 4 },
      { position: 0, fault: 0 },
      { position: 0, fault: 1 },
      { position: 0, fault: 2 },
      { position: 0, fault: 3 },
    ],
  },

  "nan-camera": {
    about: "fault 0 puts 0 / 0 into camera_x",
    files: {
      [ROOT]: `dynamic { position, fault }
${ASSET}

out field camera_x = fault / fault
out field camera_y = 2

object tree_1 = image(moveby.asset.tree) {${IMAGE}
`,
    },
    frames: [
      { position: 0, fault: 1 },
      { position: 0, fault: 0 },
    ],
  },

  "no-camera": {
    about: "no camera field at all: the default seat",
    files: {
      [ROOT]: `dynamic { position }
${ASSET}

object tree_1 = image(moveby.asset.tree) {${IMAGE}
`,
    },
    frames: [{ position: 0 }, { position: 30 }],
  },

  // ── The faults, one per code ──

  "missing-property": {
    about: "SCENE_PROPERTY: an image without roll",
    files: {
      [ROOT]: `dynamic { position }
${ASSET}

object tree_1 = image(moveby.asset.tree) {
    x = 12, y = 0, z = 20, yaw = 0, pitch = 0, scale = 1, origin_x = 0.5, origin_y = 0
}
`,
    },
  },

  "extra-property": {
    about: "SCENE_PROPERTY: an image with a property its kind does not take",
    files: {
      [ROOT]: `dynamic { position }
${ASSET}

object tree_1 = image(moveby.asset.tree) {
    x = 12, y = 0, z = 20, yaw = 0, pitch = 0, roll = 0, scale = 1, origin_x = 0.5, origin_y = 0,
    opacity = 1
}
`,
    },
  },

  "unknown-kind": {
    about: "SCENE_KIND: a call name that sorts before image and text, so it moves every kind id",
    files: {
      [ROOT]: `dynamic { position }
${ASSET}

object banner = banner(moveby.asset.tree) {${IMAGE}

object hello = text("HELLO") {${LABEL}
`,
    },
  },

  "argument-count": {
    about: "SCENE_KIND: text with two arguments",
    files: {
      [ROOT]: `dynamic { position }
out field camera_x = 0

object hello = text("A", "B") {${LABEL}
`,
    },
  },

  "literal-asset": {
    about: "SCENE_ASSET: an image whose argument is a number literal",
    files: {
      [ROOT]: `dynamic { position }
out field camera_x = 0

object tree_1 = image(7) {${IMAGE}
`,
    },
  },

  "computed-asset": {
    about: "SCENE_ASSET: an image argument that with computes, a word past the using range",
    files: {
      [ROOT]: `dynamic { position }
using { start }

move "./part.moveby" as c with { look = start + 2 }

out field camera_x = 0
out field camera_y = 2
`,
      "part.moveby": `using { look }

object board = image(look) {${IMAGE}
`,
    },
    using: { start: 0 },
  },

  "helper-field": {
    about: "SCENE_NAME: an out field that is no camera value",
    files: {
      [ROOT]: `dynamic { position }
${ASSET}

out field camera_x = 0
out field near = tree_1.z < 10
out field camera_y = 2

object tree_1 = image(moveby.asset.tree) {${IMAGE}
`,
    },
  },

  "moved-field": {
    about: "SCENE_NAME: an out field that a moved file brings",
    files: {
      [ROOT]: `dynamic { position }
${ASSET}

move "./part.moveby" as a with { moveby }

out field camera_x = 0
out field camera_y = 2
`,
      "part.moveby": `dynamic { position }
using { moveby { asset { tree } } }

object board = image(moveby.asset.tree) {${IMAGE}

out field gap = board.x * 2
`,
    },
  },

  "no-position": {
    about: "SCENE_POSITION: a scene whose dynamic inputs do not name position",
    files: {
      [ROOT]: `dynamic { time }
out field camera_x = time
`,
    },
  },
};

// ── Build ────────────────────────────────────────────────────────────────────────

/** A number as the fixture keeps it: JSON has no NaN or infinity, so those ride as words. */
function valueOf(number: number): number | string {
  if (Number.isNaN(number)) return "NaN";
  if (number === Infinity) return "Infinity";
  if (number === -Infinity) return "-Infinity";
  return number;
}

/** `{ "a.b": 1, c: 2 }` as the nested object `init` and `draw` take: `{ a: { b: 1 }, c: 2 }`. */
function nested(flat: Readonly<Record<string, number>>): Record<string, unknown> {
  const tree: Record<string, unknown> = {};
  for (const [path, value] of Object.entries(flat)) {
    const keys = path.split(".");
    let level = tree;
    for (const key of keys.slice(0, -1)) {
      level[key] ??= {};
      level = level[key] as Record<string, unknown>;
    }
    level[keys[keys.length - 1]!] = value;
  }
  return tree;
}

const base64 = (bytes: Uint8Array): string => Buffer.from(bytes).toString("base64");

async function build(name: string, fixture: Fixture): Promise<Record<string, unknown>> {
  // The program's files sit in a virtual folder; the resolver finds a moved file by its name.
  const rootUrl = `file:///${name}/${ROOT}`;
  const resolve = (path: string): string | undefined => fixture.files[path.split("/").pop()!];
  const compiled = await lang.compileSource(fixture.files[ROOT]!, rootUrl, { resolve });
  if (!compiled.ok) {
    stop(`${name} does not compile:\n${compiled.errors.map((e) => `  ${e.at} — ${e.message}`).join("\n")}`);
  }
  const wasm = lang.toWasm(compiled.bytecode);
  if (!wasm.ok) stop(`${name}: toWasm answers ${wasm.diagnostic.kind}: ${wasm.diagnostic.message}`);

  const module = await WebAssembly.compile(wasm.bytes);
  const [section] = WebAssembly.Module.customSections(module, "moveby.host");
  if (!section) stop(`${name}: the module has no moveby.host section`);
  const host = new Uint8Array(section);
  // The language's own reader names the inputs and the leaves.
  const table = lang.decodeHostTable(host);

  const built: Record<string, unknown> = {
    about: fixture.about,
    sources: fixture.files,
    dynamic: table.dynamic,
    using: table.using,
    outOffset: table.outOffset,
    leaves: table.leaves,
    // The language's reader adds `type: "call"` to a kind and `path: ""` to a slot argument; the
    // binary form carries neither.
    objects: table.objects.map((o) => ({
      name: o.name,
      firstLeaf: o.firstLeaf,
      leafCount: o.leafCount,
      kind: {
        name: o.kind.name,
        id: o.kind.id,
        args: o.kind.args.map((a) => (a.kind === "using" ? { kind: a.kind, slot: a.slot } : a)),
      },
    })),
    host: base64(host),
  };
  if (!fixture.frames) return built;

  // The using inputs: the page's values, and each asset leaf its index, in host-table order.
  const using: Record<string, number> = {};
  let asset = 0;
  for (const path of table.using) {
    if (path.startsWith("moveby.asset.")) {
      using[path] = asset++;
    } else {
      const value = fixture.using?.[path];
      if (value === undefined) stop(`${name}: no using value for ${path}`);
      using[path] = value;
    }
  }
  // One instance, the frames in order, and no frame before the first: as the library loads.
  const instance = lang.loadWasm(wasm.bytes).init(nested(using));
  const frames = fixture.frames.map((dynamic) => {
    const record = instance.draw(nested(dynamic));
    const values = table.leaves.map((path, leaf) => {
      const object = table.objects.find((o) => leaf >= o.firstLeaf && leaf < o.firstLeaf + o.leafCount);
      const value = object ? record[object.name][path.slice(object.name.length + 1)] : record[path];
      if (typeof value !== "number") stop(`${name}: no number for leaf ${path}`);
      return valueOf(value);
    });
    return { dynamic, values };
  });
  return { ...built, module: base64(wasm.bytes), frames };
}

const fixtures: Record<string, unknown> = {};
for (const [name, fixture] of Object.entries(FIXTURES)) {
  fixtures[name] = await build(name, fixture);
  console.log(`rebuild-scene-fixtures: ${name}`);
}

writeFileSync(
  OUTPUT,
  `${JSON.stringify(
    { language: { commit, loaded: "src/index.ts" }, fixtures },
    null,
    2,
  )}\n`,
);
console.log(`rebuild-scene-fixtures: wrote ${OUTPUT.pathname} from moveby-lang ${commit}`);
