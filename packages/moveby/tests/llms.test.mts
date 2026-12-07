// The gates of llms-txt Phase 1 (the RFC names each test). The package's build must have run:
// `docs/` holds the two agent files, and `dist/` holds the declarations the full text embeds.
import { describe, expect, test } from "bun:test";
import { readdirSync, readFileSync } from "node:fs";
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
import {
  declarationsBlock,
  errorsBlock,
  kindsBlock,
  readmeBlock,
  renderFull,
  renderIndex,
} from "../scripts/llms.ts";

const PACKAGE = join(import.meta.dir, "..");
const manifest = JSON.parse(readFileSync(join(PACKAGE, "package.json"), "utf8")) as {
  version: string;
  description: string;
};
const index = readFileSync(join(PACKAGE, "docs/llms.txt"), "utf8");
const full = readFileSync(join(PACKAGE, "docs/llms-full.txt"), "utf8");
const versionLine = `These pages document \`@i7r.tech/moveby\` ${manifest.version}.`;

describe("llms", () => {
  test("the two files on disk equal a fresh generation", () => {
    expect(index).toBe(renderIndex());
    expect(full).toBe(renderFull());
  });

  test("both files name the version of package.json", () => {
    expect(index).toContain(versionLine);
    expect(full).toContain(versionLine);
  });

  test("the declarations block is the shipped .d.ts, file for file", () => {
    // Walk `dist/` here, independently of the generator's own walk: every `.d.ts` file's whole
    // text, under its shipped path, in path order. A file the block loses, or one it invents,
    // breaks the equality; the containment says the file the build wrote is the one the full text
    // carries.
    const shipped: string[] = [];
    const walk = (folder: string, prefix: string): void => {
      for (const entry of readdirSync(folder, { withFileTypes: true })) {
        const path = prefix ? `${prefix}/${entry.name}` : entry.name;
        if (entry.isDirectory()) walk(join(folder, entry.name), path);
        else if (entry.name.endsWith(".d.ts")) {
          shipped.push(
            `### dist/${path}\n\n\`\`\`ts\n${readFileSync(join(folder, entry.name), "utf8").trimEnd()}\n\`\`\``,
          );
        }
      }
    };
    walk(join(PACKAGE, "dist"), "");
    const expected = shipped.sort().join("\n\n");
    expect(declarationsBlock()).toBe(expected);
    expect(full).toContain(expected);
  });

  test("the error table holds every code of ERROR_MESSAGES and no other", () => {
    const rows = [...errorsBlock().matchAll(/^\| `([A-Z0-9_]+)` \| (.+) \|$/gm)];
    const codes = rows.map((row) => row[1]!);
    expect(codes).toEqual(Object.keys(ERROR_MESSAGES).sort());
    for (const row of rows) expect(row[2]).toBe(ERROR_MESSAGES[row[1]!]);
    expect(full).toContain(errorsBlock());
  });

  test("the kinds block holds the lists of scene-module.ts", () => {
    const block = kindsBlock();
    const names = [
      ...IMAGE_PROPERTIES,
      ...LABEL_PROPERTIES,
      ...LAMP_PROPERTIES,
      ...AIM_PROPERTIES,
      ...CAMERA_FIELDS,
      ...AMBIENT_FIELDS,
      ...SKY_FIELDS,
    ];
    expect(names.length).toBeGreaterThan(20);
    for (const name of names) expect(block).toContain(`\`${name}\``);
    expect(full).toContain(block);
  });

  test("the README block is the README", () => {
    const readme = readFileSync(join(PACKAGE, "README.md"), "utf8");
    const expected = readme.slice(readme.indexOf("\n") + 1).replace(/^\s+/, "").trimEnd();
    expect(readmeBlock()).toBe(expected);
    expect(full).toContain(expected);
  });

  test("no directive is left unresolved", () => {
    expect(index).not.toMatch(/\{\{[a-zA-Z_]+\}\}/);
    expect(full).not.toMatch(/\{\{[a-zA-Z_]+\}\}/);
  });

  test("the index has the shape of the convention", () => {
    const lines = index.split("\n");
    // An H1 with the name of the site, a blockquote with the summary, then H2 sections whose lists
    // read `[name](url): notes` (llmstxt.org, "Format", v2.1).
    expect(lines[0]).toBe("# moveby");
    expect(lines).toContain(`> ${manifest.description}`);
    const headings = lines.filter((line) => line.startsWith("## "));
    expect(headings.length).toBeGreaterThanOrEqual(4);
    const lists = lines.filter((line) => line.startsWith("- "));
    expect(lists.length).toBeGreaterThanOrEqual(14);
    for (const line of lists) expect(line).toMatch(/^- \[[^\]]+\]\([^)]+\): \S/);
  });

  test("the built-ins the text lists are the compiler's table", () => {
    // The truth lives in the pinned compiler (`packages/moveby-build/package.json` pins the version):
    // the `BUILTINS` object of its `src/compile.ts`. The text's table of calls must be that table —
    // the same twelve names, each with the same arity.
    const entry = Bun.resolveSync("@i7r.tech/moveby-lang", join(PACKAGE, "..", "moveby-build"));
    const source = readFileSync(join(entry, "..", "compile.ts"), "utf8");
    const at = source.indexOf("const BUILTINS");
    const body = source.slice(at, source.indexOf("\n};", at));
    const compilerTable = new Map(
      [...body.matchAll(/^ {4}(\w+): \{ arity: (\d+)/gm)].map((row) => [row[1]!, Number(row[2])]),
    );
    expect(compilerTable.size).toBe(12);
    const start = full.indexOf("The built-in calls are twelve");
    expect(start).toBeGreaterThan(0);
    const rows = [...full.slice(start).matchAll(/^\| `([a-z]+)` \| (\d+) \|$/gm)];
    expect(rows.map((row) => row[1])).toEqual([...compilerTable.keys()]);
    for (const row of rows) expect(Number(row[2])).toBe(compilerTable.get(row[1]!));
  });

  test("the text names no decision number", () => {
    // The numbered decision list is the private design log of another repository (the plan's choice 6):
    // the prose cites the tests and the sources instead. The quoted declarations are the exception:
    // the shipped `.d.ts` doc comments cite decisions, and the block embeds them as the package ships
    // them, byte for byte — they are the package's own words, not this text's.
    const prose = full.replace(declarationsBlock(), "");
    expect(prose).not.toMatch(/\bdecisions? \d/i);
    expect(index).not.toMatch(/\bdecisions? \d/i);
  });
});
