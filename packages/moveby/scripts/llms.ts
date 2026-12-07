// The two agent files (llms-txt.md): `docs/llms.txt`, the index, and `docs/llms-full.txt`, the full
// text. The build writes both, so the version they stamp is the version this build ships — the tag,
// on a release, because publish.yml writes the tag into package.json before this build runs. Git
// holds the sources and not the files: `llms/` holds the prose a person writes, and each block a
// machine writes arrives through a `{{directive}}`.
//
//   renderIndex()   llms/index.md                        → docs/llms.txt
//   renderFull()    llms/full/*.md + the shipped output  → docs/llms-full.txt
//
// A directive names one source. A name the map below does not know is a fault in a source, and the
// build stops — no agent file can carry a hole.
import { readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { ERROR_MESSAGES } from "@repo/engine-binding/scene";
import {
  AIM_PROPERTIES,
  AMBIENT_FIELDS,
  CAMERA_FIELDS,
  IMAGE_PROPERTIES,
  LABEL_PROPERTIES,
  LAMP_PROPERTIES,
  SKY_FIELDS,
} from "@repo/engine-binding/scene-module";

const PACKAGE = join(import.meta.dir, "..");
const LLMS = join(PACKAGE, "llms");
const FULL = join(LLMS, "full");

const manifest = JSON.parse(readFileSync(join(PACKAGE, "package.json"), "utf8")) as {
  version: string;
  description: string;
};

/// The line both files carry, with the version of this build.
const VERSION_LINE = `These pages document \`@i7r.tech/moveby\` ${manifest.version}.`;

/// The object kinds the language declares, with the property list each takes, in the engine's record
/// order. One row of the kinds block per kind.
const KINDS: readonly (readonly [string, readonly string[]])[] = [
  ["image", IMAGE_PROPERTIES],
  ["text", LABEL_PROPERTIES],
  ["light", LAMP_PROPERTIES],
];

/// The `out field` names the library reads, in the block's slot order: the camera's two, then the six
/// of the light. This is the check's own table (`scene-module.ts`), not the compiler's.
const OUT_FIELDS: readonly (readonly [string, string])[] = [
  [CAMERA_FIELDS.join("`, `"), "the camera: metres right of the road, metres above its surface"],
  [AMBIENT_FIELDS.join("`, `"), "the light on the road, the ground, the cards and the labels"],
  [SKY_FIELDS.join("`, `"), "the colour of the sky: its colour, its image and the clouds"],
];

/// The block for `{{kinds}}`: each kind with its properties, which properties come together, and the
/// `out field` names. Built from the seven lists of `scene-module.ts`, so a list that grows turns up
/// here at the next build.
export function kindsBlock(): string {
  const lines = [
    "The scene declares objects of three kinds. Each kind takes its own properties, and each property",
    "is a value the scene module writes every frame:",
    "",
    "| Kind | Its properties |",
    "|---|---|",
    ...KINDS.map(([name, properties]) => `| \`${name}\` | ${properties.map((p) => `\`${p}\``).join(", ")} |`),
    "",
    "A `light` that declares all three of `yaw`, `pitch` and `cone` is a beam. A light that declares",
    "none of them is a lamp: it shines in all directions.",
    "",
    "The scene writes its values out under these `out field` names, and the library reads each one",
    "into the engine:",
    "",
    "| `out field` | What it feeds |",
    "|---|---|",
    ...OUT_FIELDS.map(([names, feeds]) => `| \`${names}\` | ${feeds} |`),
  ];
  return lines.join("\n");
}

/// Every declaration file of `dist/`, in path order: the path it ships under, and its text.
function declarationFiles(): { path: string; text: string }[] {
  const found: { path: string; text: string }[] = [];
  const walk = (folder: string, prefix: string): void => {
    for (const entry of readdirSync(folder, { withFileTypes: true })) {
      const path = prefix ? `${prefix}/${entry.name}` : entry.name;
      if (entry.isDirectory()) walk(join(folder, entry.name), path);
      else if (entry.name.endsWith(".d.ts")) {
        found.push({
          path: `dist/${path}`,
          text: readFileSync(join(folder, entry.name), "utf8").trimEnd(),
        });
      }
    }
  };
  walk(join(PACKAGE, "dist"), "");
  return found.sort((a, b) => (a.path < b.path ? -1 : a.path > b.path ? 1 : 0));
}

/// The block for `{{declarations}}`: the shipped declarations, file for file, with their doc
/// comments. What the entry exports and what the engine glue offers both read here as the package
/// ships them — not through a second reader that could drift from the bytes.
export function declarationsBlock(): string {
  return declarationFiles()
    .map((file) => `### ${file.path}\n\n\`\`\`ts\n${file.text}\n\`\`\``)
    .join("\n\n");
}

/// The block for `{{errors}}`: every code of `ERROR_MESSAGES` and its message, one row each, in code
/// order. `ERROR_MESSAGES` joins the codes of the load and the draw; the build's diagnostics are a
/// different table, and the prose names them apart.
export function errorsBlock(): string {
  const codes = Object.keys(ERROR_MESSAGES).sort();
  return ["| Code | Message |", "|---|---|", ...codes.map((code) => `| \`${code}\` | ${ERROR_MESSAGES[code]} |`)].join(
    "\n",
  );
}

/// The block for `{{readme}}`: the README as it is, after its title. The title is this file's own
/// heading; the README speaks to a person, and an agent reads it the same way.
export function readmeBlock(): string {
  const readme = readFileSync(join(PACKAGE, "README.md"), "utf8");
  return readme.slice(readme.indexOf("\n") + 1).replace(/^\s+/, "").trimEnd();
}

const DIRECTIVE = /\{\{([a-zA-Z_]+)\}\}/g;

/// Replace every `{{name}}` of `text` with its block. A name the map does not know stops the build.
function apply(text: string, blocks: Record<string, string>): string {
  return text.replace(DIRECTIVE, (_whole, name: string) => {
    const block = blocks[name];
    if (block === undefined) {
      throw new Error(`an agent-file source holds an unknown directive {{${name}}}`);
    }
    return block;
  });
}

/// No directive survives: one left here is a typo, or a block that carried its own `{{...}}`.
function assertApplied(text: string): string {
  const left = text.match(DIRECTIVE);
  if (left) throw new Error(`an agent file holds an unresolved directive ${left[0]}`);
  return text;
}

/// The index: the sources' prose, with the two facts of this build filled in.
export function renderIndex(): string {
  const source = readFileSync(join(LLMS, "index.md"), "utf8");
  return apply(source, { description: manifest.description, version: manifest.version });
}

/// The full text: one title, the version line, the description, then the files of `llms/full/` in
/// name order. Every block is replaced, and the HTML comments are dropped — they carry the test or
/// the sample that reproduces a sentence, for the reviewer of the sources, not for the agent that
/// reads the text.
export function renderFull(): string {
  const files = readdirSync(FULL).filter((name) => name.endsWith(".md")).sort();
  const body = files.map((name) => readFileSync(join(FULL, name), "utf8").trim()).join("\n\n");
  const header = ["# moveby — the full text for agents", "", VERSION_LINE, manifest.description].join("\n");
  const text = apply(`${header}\n\n${body}\n`, {
    description: manifest.description,
    version: manifest.version,
    kinds: kindsBlock(),
    declarations: declarationsBlock(),
    errors: errorsBlock(),
    readme: readmeBlock(),
  });
  return assertApplied(text.replace(/<!--[\s\S]*?-->\n?/g, ""));
}

/// Write both files into `docs/`, which the package packs.
export function writeLlms(): void {
  const index = renderIndex();
  const full = renderFull();
  writeFileSync(join(PACKAGE, "docs", "llms.txt"), index);
  writeFileSync(join(PACKAGE, "docs", "llms-full.txt"), full);
  console.log(`llms: docs/llms.txt ${index.length} B, docs/llms-full.txt ${full.length} B`);
}
