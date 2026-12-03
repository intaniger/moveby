// The asset files (docs-integrator-gaps Phase 3): the Quick Start links each file that it names, and the site holds no
// copy of the Minecraft font pair, whose license nothing here gives.
import { describe, expect, test } from "bun:test";
import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { join, relative } from "node:path";
import { SAMPLES, SITE, sampleFolders } from "../scripts/samples.mts";
import { BUILD, page, unescapeHtml } from "./built.mts";

const FONT_FILE = "kenpixel_square_fnt.json";
/// The glyph sheet that the site shipped before: the library's test fixture.
const OLD_SHEET = join(SITE, "../../packages/moveby/fixtures/glyphs.png");

/// Every file under a folder.
function files(folder: string): string[] {
  return readdirSync(folder).flatMap((name) => {
    const path = join(folder, name);
    return statSync(path).isDirectory() ? files(path) : [path];
  });
}

describe("assets", () => {
  test("every file the Quick Start names has a link that the built site serves", () => {
    const html = page("/quick-start/");
    const text = unescapeHtml(html.replace(/<!--[\s\S]*?-->/g, "").replace(/<[^>]+>/g, ""));
    // The images and the font file: the files that a reader cannot write from the page's code blocks.
    const named = [...new Set(text.match(/\w+\.png|\w+_fnt\.json/g))].sort();
    expect(named).toEqual(["fields.png", "glyphs.png", FONT_FILE, "sprites.png"]);
    const links = [...html.matchAll(/<a href="([^"]*)" download/g)].map((match) => new URL(match[1]!, "http://site/quick-start/").pathname);
    for (const name of named) {
      expect({ name, linked: links.includes(`/${name}`) }).toEqual({ name, linked: true });
      expect({ name, served: existsSync(join(BUILD, name)) }).toEqual({ name, served: true });
    }
    // The font file that a reader saves is the one that each sample builds with.
    const served = readFileSync(join(BUILD, FONT_FILE));
    const copies = sampleFolders().filter((folder) => existsSync(join(folder, FONT_FILE)));
    expect(copies.length).toBeGreaterThanOrEqual(9);
    for (const folder of copies) expect({ folder, same: readFileSync(join(folder, FONT_FILE)).equals(served) }).toEqual({ folder, same: true });
  });

  test("the site holds no copy of the Minecraft font", () => {
    expect(readFileSync(join(SITE, "static/glyphs.png")).equals(readFileSync(OLD_SHEET))).toBe(false);
    const roots = [SAMPLES, join(SITE, "static")];
    // `latin1` reads any byte, so an image or a track is searched too.
    const found = roots
      .flatMap(files)
      .filter((path) => /minecraft/i.test(relative(SITE, path)) || /minecraft/i.test(readFileSync(path, "latin1")))
      .map((path) => relative(SITE, path));
    expect(found).toEqual([]);
  });
});
