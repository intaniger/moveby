// The gate of "the landing page" (landing-page Phases 1 to 5). Each test reads the BUILT site (`bun run --cwd
// apps/site build` once), the same files a visitor gets. The drawing and the motion are the Chrome check
// (`bun run --cwd apps/site check`).
import { describe, expect, test } from "bun:test";
import { copyFileSync, existsSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { SAMPLES, SITE, buildSample, findNode } from "../scripts/samples.mts";
import { SIZE_JSON } from "../scripts/size.mts";
import { ROWS_JSON, VARIANT_SAMPLES, loadExcerpt, loadVariant, loadVariantSource, sampleRows } from "../scripts/curves.mts";
import { CURVES, ROWS, curveOf } from "../src/lib/curves.ts";
import { STEPS, bundlephobia, kB } from "../src/lib/landing.ts";
import { TOP } from "../src/lib/nav.ts";
import { page, routes, unescapeHtml } from "./built.mts";

/// The installed package: the one that the site's pages talk about.
const PACKAGE_DIR = join(SITE, "node_modules/@i7r.tech/moveby");
const PACKAGE = JSON.parse(readFileSync(join(PACKAGE_DIR, "package.json"), "utf8")) as {
  name: string;
  version: string;
  dependencies?: object;
  peerDependencies?: object;
};

/// The `href` of each link in the top bar's section list.
function topLinks(html: string): string[] {
  const nav = /<nav class="toplinks"[^>]*>([\s\S]*?)<\/nav>/.exec(html);
  if (!nav) return [];
  return [...nav[1]!.matchAll(/\bhref="([^"]*)"/g)].map((match) => match[1]!);
}

describe("landing: the shell", () => {
  test("landing > the top bar links to four sections on every page", () => {
    const all = routes();
    expect(all.length).toBeGreaterThanOrEqual(8);
    expect(TOP).toHaveLength(4);
    for (const route of all) expect({ route, links: topLinks(page(route)) }).toEqual({ route, links: TOP.map((entry) => entry.href) });
    // Each link lands on a page that the site built.
    for (const entry of TOP) expect(all).toContain(entry.href);
  });

  test("landing > the home page has no side navigation", () => {
    expect(/class="sidenav\b/.test(page("/"))).toBe(false);
    // The test bites: every other page keeps its side navigation.
    for (const route of routes().filter((route) => route !== "/")) {
      expect({ route, sidenav: /class="sidenav\b/.test(page(route)) }).toEqual({ route, sidenav: true });
    }
  });
});

describe("landing: the hero", () => {
  test("landing > the hero holds one primary call to action, to /quick-start/", () => {
    const home = page("/");
    // The primary button is the one element with the `btn` class, and it is a link.
    expect([...home.matchAll(/class="btn[ "]/g)]).toHaveLength(1);
    expect([...home.matchAll(/<a class="btn" href="([^"]*)"/g)].map((match) => match[1])).toEqual(["/quick-start/"]);
    // The secondary call is a plain link, to the playground.
    expect([...home.matchAll(/<a class="second" href="([^"]*)"/g)].map((match) => match[1])).toEqual(["/playground/"]);
  });

  test("landing > the install line names @i7r.tech/moveby", () => {
    const line = /<div class="install"><span><span class="dollar"[^>]*>\$<\/span>([^<]*)<\/span>/.exec(page("/"));
    expect(line).not.toBeNull();
    // The line is the file's text, and the file's text is the install command of the installed package's name.
    const file = readFileSync(join(SAMPLES, "landing/install.txt"), "utf8").trimEnd();
    expect(unescapeHtml(line![1]!)).toBe(file);
    expect(file).toBe(`npm install ${PACKAGE.name}`);
    expect(PACKAGE.name).toBe("@i7r.tech/moveby");
  });
});

/// The text of every code block of a built page: what a visitor reads, with no markup.
function codeBlocks(html: string): string[] {
  return [...html.matchAll(/<pre><code>([\s\S]*?)<\/code><\/pre>/g)].map((match) =>
    unescapeHtml(match[1]!.replace(/<!---->/g, "").replace(/<[^>]+>/g, "")),
  );
}

/// The text of every file that a code block may come from.
function sampleFiles(dir = SAMPLES): { path: string; text: string }[] {
  const found: { path: string; text: string }[] = [];
  for (const name of readdirSync(dir)) {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) found.push(...sampleFiles(path));
    else if (/\.(ts|json|moveby|txt)$/.test(name)) found.push({ path, text: readFileSync(path, "utf8") });
  }
  return found;
}

/// The gzip length of a file at level 9, by the system `gzip` with no name in the header (`-n`): another
/// implementation of deflate than `scripts/size.mts` uses. For the same bytes its stream is a little different.
function gzipBytes(file: string): number {
  const run = Bun.spawnSync(["gzip", "-9", "-n", "-c", file]);
  expect(run.exitCode).toBe(0);
  return run.stdout.length;
}

describe("landing: the facts and the steps", () => {
  const home = page("/");
  const facts = /<section class="facts"[^>]*>([\s\S]*?)<\/section>/.exec(home)?.[1] ?? "";

  test("landing > the facts row holds three facts", () => {
    const each = [...facts.matchAll(/<div class="fact">([\s\S]*?)<\/div>/g)].map((match) => match[1]!);
    expect(each).toHaveLength(3);
    const headings = each.map((fact) => /<h3[^>]*>([^<]*)<\/h3>/.exec(fact)![1]);
    expect(headings[0]).toBe("One package");
    expect(headings[1]).toMatch(/^\d+ kB gzipped$/);
    expect(headings[2]).toBe("Raw WebGL");
    // Each fact is one short line with one link.
    for (const fact of each) expect([...fact.matchAll(/<a /g)]).toHaveLength(1);
    // Fact 2 links to bundlephobia, at the installed version.
    expect(facts).toContain(`href="${bundlephobia(PACKAGE.name, PACKAGE.version)}"`);
    // The sources of facts 1 and 3, in the installed package: a prebuilt engine, and no dependency of any kind.
    expect(statSync(join(PACKAGE_DIR, "dist/engine/wasm_engine_bg.wasm")).size).toBeGreaterThan(100_000);
    expect(PACKAGE.dependencies).toBeUndefined();
    expect(PACKAGE.peerDependencies).toBeUndefined();
  });

  test("landing > the size fact equals the minified, gzipped size of the installed package", async () => {
    // The package's JS, minified by `bun build` on the command line (the build uses `Bun.build`), and its engine.
    const folder = mkdtempSync(join(tmpdir(), "moveby-size-"));
    try {
      const out = join(folder, "index.js");
      const run = Bun.spawnSync([process.execPath, "build", join(PACKAGE_DIR, "dist/index.js"), "--minify", "--target=browser", "--outfile", out]);
      expect(run.exitCode).toBe(0);
      const wasm = join(PACKAGE_DIR, "dist/engine/wasm_engine_bg.wasm");
      // The build's method, run again here: the page and `size.json` must hold exactly these bytes.
      const gz = (file: string) => Bun.gzipSync(new Uint8Array(readFileSync(file)), { level: 9 }).length;
      const measured = { js: gz(out), engine: gz(wasm) };
      const total = measured.js + measured.engine;
      // What the page says, in the heading's tooltip (the exact bytes) and in its text (kilobytes).
      const tip = /<h3 title="(\d+) bytes gzipped: the JS (\d+) and the engine (\d+)">(\d+) kB gzipped<\/h3>/.exec(facts);
      expect(tip).not.toBeNull();
      expect(tip!.slice(1).map(Number)).toEqual([total, measured.js, measured.engine, kB(total)]);
      const words = /The JS is (\d+) kB and the engine is (\d+) kB/.exec(facts);
      expect(words!.slice(1).map(Number)).toEqual([kB(measured.js), kB(measured.engine)]);
      // The sum of the rounded parts is the rounded total, so the page does not contradict itself.
      expect(kB(measured.js) + kB(measured.engine)).toBe(kB(total));
      // And the generated file is the measurement of the installed version, not a stale one.
      expect(JSON.parse(readFileSync(SIZE_JSON, "utf8"))).toEqual({ version: PACKAGE.version, ...measured, total });
      // Another implementation of deflate (the system `gzip`) gives the same kilobytes, and bytes within 1 %: a
      // wrong file, or a part left out, would not.
      const other = { js: gzipBytes(out), engine: gzipBytes(wasm) };
      expect([kB(other.js), kB(other.engine), kB(other.js + other.engine)]).toEqual([kB(measured.js), kB(measured.engine), kB(total)]);
      expect(Math.abs(other.js + other.engine - total) / total).toBeLessThan(0.01);
    } finally {
      rmSync(folder, { recursive: true, force: true });
    }
  });

  test("landing > every code block on the home page comes from a sample file", () => {
    const files = sampleFiles();
    const blocks = codeBlocks(home);
    // Three steps and three curve cards, at least.
    expect(blocks.length).toBeGreaterThanOrEqual(3);
    for (const block of blocks) {
      const source = files.find((file) => file.text.replace(/\r/g, "").includes(block));
      expect({ block: block.slice(0, 60), found: source !== undefined }).toEqual({ block: block.slice(0, 60), found: true });
    }
    // The test bites: text that no file holds is not found.
    expect(files.some((file) => file.text.includes("npm install not-the-package"))).toBe(false);
  });

  test("landing > each step shows lines of its file, and the lines hold what the step is about", () => {
    const blocks = codeBlocks(home);
    for (const step of STEPS) {
      const all = readFileSync(join(SAMPLES, step.path), "utf8").replace(/\n$/, "").split("\n");
      const shown = (step.lines ? all.slice(step.lines[0] - 1, step.lines[1]) : all).join("\n");
      expect({ step: step.title, holds: shown.includes(step.needle) }).toEqual({ step: step.title, holds: true });
      expect(blocks).toContain(shown);
      // A step is 4 to 8 lines, as the plan says; the one-line command of the build step is the exception: it has two.
      expect(shown.split("\n").length).toBeLessThanOrEqual(8);
    }
  });

  test("landing > the build step is the command that the site builds its samples with", () => {
    // The command in the step names the same files that `buildSample` passes to `moveby build` in the Quick
    // Start's folder, and the files that it says it writes are the files that the build leaves there.
    const text = readFileSync(join(SAMPLES, "landing/build.txt"), "utf8");
    const args = /\$ npx moveby build (.*)\n/.exec(text)![1]!.split(" ");
    const folder = join(SAMPLES, "quick-start");
    expect(buildSample(folder, findNode()).exitCode).toBe(0);
    expect(args).toEqual(["scene.moveby", "road.json", ...(existsSync(join(folder, "atlas.json")) ? ["atlas.json"] : [])]);
    // The steps show the scene and the road that this command reads, from the same folder.
    expect(STEPS.map((step) => step.path)).toEqual(expect.arrayContaining(["quick-start/road.json", "quick-start/scene.moveby"]));
    const written = /# writes (.*)\n/.exec(text)![1]!.split(/, | and /);
    expect(written).toEqual(["track.bin", "scene.wasm", "track.d.ts"]);
    for (const name of written) expect(statSync(join(folder, name)).size).toBeGreaterThan(0);
  });
});

/// The ids of the curve cards that a built page shows, in order.
const cardIds = (html: string): string[] => [...html.matchAll(/<section class="curve[ "][^>]*\bdata-curve="([^"]*)"/g)].map((match) => match[1]!);

/// The text of a built fragment: no markup, no comment markers, one space between words.
const plain = (html: string): string => unescapeHtml(html.replace(/<!---->/g, "").replace(/<[^>]+>/g, "")).replace(/\s+/g, " ").trim();

/// The cards that the home page shows. Tiger chose these three (landing-page, Decision). The other five of `CURVES`
/// show on `/showcase/`.
const HOME_CARDS = ["log_1", "chaos", "tiger_teaching"];

describe("landing: the showcase route", () => {
  const showcase = page("/showcase/");

  test("landing > /showcase/ holds the five other cards and the scrubbing prose", () => {
    // The five that the home page does not show, in the order of `CURVES`.
    const others = CURVES.map((def) => def.id).filter((id) => !HOME_CARDS.includes(id));
    expect(others).toHaveLength(5);
    expect(cardIds(showcase)).toEqual(others);
    // The scrubbing prose: its heading, its claim and its reset.
    expect(showcase).toContain('<h2 id="scrubbing">');
    const text = plain(showcase);
    expect(text).toContain("a frame costs the same wherever you drag");
    expect(text).toContain("scene.reset() clears every such clock");
    // The dialect note stands above the first card, and it names the command that refuses the dialect.
    const above = plain(showcase.slice(0, showcase.search(/<section class="curve[ "]/)));
    expect(above).toContain("moveby build command refuses that dialect");
  });

  test("landing > the dialect note is true: moveby build refuses a production-dialect object", () => {
    // The Quick Start's files, with its tree written as the production ride writes an object: `cell(N)` with `s`,
    // `lateral` and `elevationM`. The build must stop at the library's check, with the code `SCENE_KIND`.
    const source = join(SAMPLES, "quick-start");
    const folder = mkdtempSync(join(tmpdir(), "moveby-dialect-"));
    try {
      for (const name of ["road.json", "atlas.json", "kenpixel_square_fnt.json"]) copyFileSync(join(source, name), join(folder, name));
      const scene = readFileSync(join(source, "scene.moveby"), "utf8");
      const tree = /object tree = image\(moveby\.asset\.tree\) \{[^}]*\}/;
      expect(tree.test(scene)).toBe(true);
      // The control: the unchanged scene builds.
      writeFileSync(join(folder, "scene.moveby"), scene);
      expect(buildSample(folder, findNode()).exitCode).toBe(0);
      writeFileSync(join(folder, "scene.moveby"), scene.replace(tree, "object tree = cell(0) { s = 30, lateral = 8, elevationM = 0 }"));
      const refused = buildSample(folder, findNode());
      expect(refused.exitCode).not.toBe(0);
      expect(refused.output).toContain("SCENE_KIND");
    } finally {
      rmSync(folder, { recursive: true, force: true });
    }
  });

  test("landing > no curve card shows on both pages", () => {
    const home = cardIds(page("/"));
    const other = cardIds(showcase);
    expect(home.length).toBeGreaterThan(0);
    expect(other.length).toBeGreaterThan(0);
    expect(home.filter((id) => other.includes(id))).toEqual([]);
    // Together the two pages hold all of `CURVES`, once each.
    expect([...home, ...other].sort()).toEqual(CURVES.map((def) => def.id).sort());
    expect(home).toEqual(HOME_CARDS);
  });

  test("landing > the delta limit stands next to the scrubbing claim", () => {
    // The two paragraphs that follow the heading `scrubbing`, with nothing between them: the claim, then its limit.
    const pair = /<h2 id="scrubbing">[\s\S]*?<\/h2>\s*<p>([\s\S]*?)<\/p>\s*<p>([\s\S]*?)<\/p>/.exec(showcase);
    expect(pair).not.toBeNull();
    const [claim, limit] = [plain(pair![1]!), plain(pair![2]!)];
    expect(claim).toContain("a frame costs the same wherever you drag");
    expect(limit).toContain("delta time");
    expect(limit).toContain("starts at 0 where you land");
    // The test bites: the limit is in the second paragraph and not in the first.
    expect(claim).not.toContain("delta time");
  });
});

// ---- Phase 5: the three curve rows ----

/// The text of every curve row of a built page, by id: from the row's opening tag to the next row's, or to the end.
function rowBlocks(html: string): Record<string, string> {
  const parts = html.split('<section class="curve row').slice(1);
  return Object.fromEntries(parts.map((part) => [/data-curve="([^"]*)"/.exec(part)![1]!, part]));
}

/// The excerpt's property names, and the names that the variant gives them.
const DIALECT: [string, string][] = [["lateral", "x"], ["elevationM", "y"], ["s", "z"], ["scale", "scale"]];

/// The largest difference between the production excerpt and a variant's module, over every object, every property
/// of `DIALECT` and every position of the curve's sweep.
function maxDifference(excerpt: any, variant: any, from: number, to: number, steps: number): number {
  let largest = 0;
  for (let step = 0; step <= steps; step++) {
    const position = from + ((to - from) * step) / steps;
    const a = excerpt.draw({ position, time: 0 });
    const b = variant.draw({ position });
    for (const object of Object.keys(a).filter((key) => !key.startsWith("$"))) {
      for (const [was, now] of DIALECT) largest = Math.max(largest, Math.abs(a[object][was] - b[object][now]));
    }
  }
  return largest;
}

describe("landing: the curve rows", () => {
  const home = page("/");
  const blocks = rowBlocks(home);

  test("landing > the first three curve rows are log_1, chaos and tiger_teaching", () => {
    expect(Object.keys(blocks)).toEqual(HOME_CARDS);
    expect(ROWS.map((row) => row.id)).toEqual(HOME_CARDS);
    // The rows come before the three steps, and each one holds a plot box, a code block and a canvas of its own.
    expect(home.lastIndexOf('<section class="curve row')).toBeLessThan(home.indexOf('class="steps'));
    for (const [id, block] of Object.entries(blocks)) {
      expect({ id, plots: [...block.matchAll(/class="plot[ "]/g)].length >= 1 }).toEqual({ id, plots: true });
      expect({ id, code: [...block.matchAll(/<pre><code>/g)].length }).toEqual({ id, code: 1 });
      expect({ id, canvases: [...block.matchAll(/class="playground[ "]/g)].length }).toEqual({ id, canvases: 1 });
    }
    // The hero and the three rows: four canvases on the page, and a link to /showcase/ after the rows.
    expect([...home.matchAll(/class="playground[ "]/g)]).toHaveLength(4);
    expect(home.lastIndexOf('href="/showcase/"')).toBeGreaterThan(home.lastIndexOf('<section class="curve row'));
  });

  test("landing > each curve row names the variant of its canvas", () => {
    for (const [id, block] of Object.entries(blocks)) {
      // The row, and the canvas inside it, name the same variant: the row's own id.
      expect({ id, row: /data-variant="([^"]*)"/.exec(block)![1] }).toEqual({ id, row: id });
      expect({ id, canvas: /class="playground[ "][^>]*data-variant="([^"]*)"/.exec(block)?.[1] }).toEqual({ id, canvas: id });
      // That variant is a folder of samples with the files the site publishes, and the site's build holds them.
      for (const name of ["scene.moveby", "road.json", "atlas.json", "variant.json"]) expect(existsSync(join(VARIANT_SAMPLES, id, name))).toBe(true);
      for (const name of ["track.bin", "scene.wasm"]) expect(statSync(join(SITE, "build/tracks", id, name)).size).toBeGreaterThan(0);
      // The code block shows lines of that variant's scene.
      const row = ROWS.find((entry) => entry.id === id)!;
      const text = readFileSync(join(VARIANT_SAMPLES, id, "scene.moveby"), "utf8").split("\n");
      const shown = text.slice(row.show[0] - 1, row.show[1]).join("\n");
      expect(shown).toContain(row.needle);
      expect(codeBlocks(block)).toEqual([shown]);
    }
  });

  test("landing > a row's plot equals its variant at the sampled positions", async () => {
    const stored = JSON.parse(readFileSync(ROWS_JSON, "utf8")) as Record<string, { x: number[]; series: Record<string, number[]> }>;
    // The file that the page bundles is what the sampler makes now.
    expect(stored).toEqual(await sampleRows());
    for (const row of ROWS) {
      const def = curveOf(row.id);
      // The module that the canvas fetches from the built site, drawn at every position of the plot.
      const variant = await loadVariant(row, join(SITE, "build/tracks", row.id, "scene.wasm"));
      const curve = stored[row.id]!;
      expect(curve.x).toHaveLength(def.sweep.steps + 1);
      expect(Object.keys(curve.series)).toEqual(row.series.map((entry) => entry.name));
      curve.x.forEach((position, at) => {
        const frame = variant.draw({ position });
        for (const entry of row.series) {
          expect({ row: row.id, position, series: entry.name, value: Math.round(frame[entry.object][entry.prop] * 1e4) / 1e4 }).toEqual({
            row: row.id,
            position,
            series: entry.name,
            value: curve.series[entry.name]![at],
          });
        }
      });
    }
  });

  test("landing > the formulas of a variant equal the formulas of its production excerpt", async () => {
    for (const row of ROWS) {
      const def = curveOf(row.id);
      const { from, to, steps } = def.sweep;
      // The same compiler on both sides: the excerpt in the ride's dialect, the variant in the library's. Every
      // object, bit for bit, over the whole sweep.
      const difference = maxDifference(await loadExcerpt(def), await loadVariant(row), from, to, steps);
      expect({ row: row.id, difference }).toEqual({ row: row.id, difference: 0 });
    }
  });

  test("landing > the formulas test bites: one constant changed in a variant alone makes it red", async () => {
    // A spring constant, a seed and a decay rate: one constant in each variant, written differently.
    const changes: [string, string, string][] = [
      ["log_1", "spring(1.4285714286, 4, t)", "spring(1.4, 4, t)"],
      ["chaos", "0.25, 0.8, 0.6, 5, t", "0.25, 0.8, 0.6, 6, t"],
      ["tiger_teaching", "15exp(-1.2 * _clock)", "15exp(-1.3 * _clock)"],
    ];
    for (const [id, was, now] of changes) {
      const row = ROWS.find((entry) => entry.id === id)!;
      const def = curveOf(id);
      const text = readFileSync(join(VARIANT_SAMPLES, id, "scene.moveby"), "utf8");
      expect({ id, held: text.includes(was) }).toEqual({ id, held: true });
      const changed = await loadVariantSource(row, text.replace(was, now));
      const { from, to, steps } = def.sweep;
      expect({ id, red: maxDifference(await loadExcerpt(def), changed, from, to, steps) > 1e-3 }).toEqual({ id, red: true });
    }
  });

  test("landing > each row's object is in front of the camera, and in view, for part of the sweep", async () => {
    // The plots are formulas, and a formula can put an object where no camera looks. Read each module over its sweep:
    // some position has the object ahead of the camera, with a size, and within 45 degrees of straight ahead (the
    // engine's focal is 1 / tan 75 degrees, `base/consts.rs`, so that is well inside the frame).
    for (const row of ROWS) {
      const def = curveOf(row.id);
      const variant = await loadVariant(row);
      const { from, to, steps } = def.sweep;
      const seen = new Map<string, number>();
      for (let step = 0; step <= steps; step++) {
        const position = from + ((to - from) * step) / steps;
        const frame = variant.draw({ position });
        for (const object of new Set(row.series.map((entry) => entry.object))) {
          const { x, z, scale } = frame[object];
          const ahead = z - position;
          if (ahead > 1 && scale > 0 && Math.abs(x) < ahead) seen.set(object, (seen.get(object) ?? 0) + 1);
        }
      }
      for (const object of new Set(row.series.map((entry) => entry.object))) {
        expect({ row: row.id, object, seen: (seen.get(object) ?? 0) > 0 }).toEqual({ row: row.id, object, seen: true });
      }
    }
  });
});

describe("landing: the end of the page", () => {
  test("landing > the page ends with a row of four links to the pages that come next", () => {
    const next = /<section class="next"[^>]*>([\s\S]*?)<\/section>/.exec(page("/"));
    expect(next).not.toBeNull();
    const links = [...next![1]!.matchAll(/\bhref="([^"#][^"]*)"/g)].map((match) => match[1]);
    expect(links).toEqual(["/quick-start/", "/playground/", "/reference/cli/", "/planned/"]);
    // Each link lands on a page that the site built, and the row is the last section of the home page.
    for (const link of links) expect(routes()).toContain(link);
    const home = page("/");
    expect(home.lastIndexOf('<section class="next"')).toBeGreaterThan(home.lastIndexOf('<section class="curve row'));
    expect(home.slice(home.indexOf("</section>", home.lastIndexOf('<section class="next"')))).not.toContain("<section");
  });
});
