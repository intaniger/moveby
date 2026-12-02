// The gate of "the showcase page" (showcase-page Phases 1 and 3).
// Phase 1: Launch Night builds with the installed package's `moveby build`, and the module it makes gives the
// numbers its comments claim. The frames run through the installed package's `loadTrack` and `Track.draw`: the
// real engine, the same code that `scene.draw` runs first (it needs no canvas). The drawing is the Chrome check
// (`bun run --cwd apps/site check`).
// Phase 3: the eight curves of the showcase (three on the home page, five on /showcase/). Each card's claim is a
// number that the test derives from the constants in the excerpt, then compares with the sampled curve
// (`scripts/curves.mts`).
import { beforeAll, describe, expect, test } from "bun:test";
import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";
import { asset, loadTrack, type Track } from "@i7r.tech/moveby";
import { COMPILER, CURVES_JSON, CURVE_SAMPLES, loadExcerpt, sampleCurves, sweepOf } from "../scripts/curves.mts";
import { SAMPLES, buildSample, findNode } from "../scripts/samples.mts";
import { CURVES, type CurveDef, type SampledCurves } from "../src/lib/curves.ts";

const FOLDER = join(SAMPLES, "showcase/launch-night");
const bytes = (name: string) => new Uint8Array(readFileSync(join(FOLDER, name)));
const ASSETS: { name: string; cell: number; width: number; height: number }[] = JSON.parse(
  readFileSync(join(FOLDER, "variant.json"), "utf8"),
).assets;

/// The scene's `anchor` (`scene.moveby`): the road distance at which the parcel is dropped.
const ANCHOR = 100;
/// The rows of the engine's value block: the camera (2 slots), the assets' sizes (2 each), then 9 values for
/// each object (x, y, z, yaw, pitch, roll, scale, origin_x, origin_y), in the order the scene declares them.
const CAMERA = 2;
const RECORD = 9;
const OBJECTS = [
  "parcel",
  "parcel_shadow",
  "comet",
  ...["fw_a", "fw_b", "fw_c"].flatMap((fw) => ["shell", ...[0, 1, 2, 3, 4, 5, 6, 7].map((k) => `spark_${k}`)].map((o) => `${fw}.${o}`)),
];
const FIELD = { x: 0, y: 1, z: 2, scale: 6 } as const;

async function freshTrack(): Promise<Track> {
  return loadTrack(bytes("track.bin"), bytes("scene.wasm"), { assets: ASSETS.map((entry) => asset(entry.name, entry)) });
}

/// One frame, and a reader of the values the engine now holds for one object.
function draw(track: Track, position: number, time: number) {
  track.draw({ position, time });
  const block = track.engine.value_view();
  return (object: string, field: keyof typeof FIELD): number => {
    const at = OBJECTS.indexOf(object);
    if (at < 0) throw new Error(`no object named ${object}`);
    return block[CAMERA + ASSETS.length * 2 + at * RECORD + FIELD[field]]!;
  };
}

/// The local maxima of a series: a value above its left neighbour and not below its right one.
function peaks(series: number[]): number[] {
  const found: number[] = [];
  for (let i = 1; i < series.length - 1; i++) if (series[i]! > series[i - 1]! && series[i]! >= series[i + 1]!) found.push(series[i]!);
  return found;
}

describe("showcase: Launch Night", () => {
  beforeAll(() => {
    expect({ folder: FOLDER, ...buildSample(FOLDER, findNode()) }).toMatchObject({ exitCode: 0 });
  });

  test("launch-night builds with moveby build", async () => {
    for (const name of ["track.bin", "scene.wasm", "track.d.ts"]) expect(statSync(join(FOLDER, name)).size).toBeGreaterThan(0);
    // The order of `OBJECTS` is the module's. Check it against the scene's own placements, so a scene that
    // reorders its objects turns this red and not the numbers below.
    const frame = draw(await freshTrack(), 0, 0);
    expect([frame("parcel", "x"), frame("parcel", "z")]).toEqual([6, ANCHOR + 40]);
    expect([frame("fw_a.shell", "x"), frame("fw_a.shell", "z")]).toEqual([-16, ANCHOR + 90]);
    expect([frame("fw_b.shell", "x"), frame("fw_b.shell", "z")]).toEqual([18, ANCHOR + 105]);
    expect([frame("fw_c.shell", "x"), frame("fw_c.shell", "z")]).toEqual([0, ANCHOR + 120]);
  });

  test("launch-night bounce peaks equal 14 * 0.62^(2n)", async () => {
    // The parcel's clock runs 0 to 7 s over the 70 m after `anchor`. Sweep that road in 5 mm steps.
    const track = await freshTrack();
    const height: number[] = [];
    for (let i = 0; i <= 14000; i++) height.push(draw(track, ANCHOR + i * 0.005, 0)("parcel", "y"));
    const found = peaks(height);
    expect(found).toHaveLength(5);
    found.forEach((peak, n) => expect(peak).toBeCloseTo(14 * 0.62 ** (2 * (n + 1)), 3));
  });

  test("launch-night firework shell peaks at its height", async () => {
    // At position 185 the three blocks are on (they turn on at anchor + 50, + 65 and + 80), so each shell's
    // `delta time` runs with the clock. Every shell tops out at the `height` of its `move` line.
    const track = await freshTrack();
    const top: Record<string, number> = { "fw_a.shell": 0, "fw_b.shell": 0, "fw_c.shell": 0 };
    for (let i = 0; i <= 600; i++) {
      const frame = draw(track, 185, i / 60);
      for (const shell of Object.keys(top)) top[shell] = Math.max(top[shell]!, frame(shell, "y"));
    }
    expect(top["fw_a.shell"]).toBeCloseTo(22, 3);
    expect(top["fw_b.shell"]).toBeCloseTo(28, 3);
    expect(top["fw_c.shell"]).toBeCloseTo(34, 3);
  });

  test("launch-night: an output with no delta equals a fresh instance after any history", async () => {
    const rode = await freshTrack();
    for (let i = 0; i < 3000; i++) draw(rode, i * 0.05, i / 60);
    const back = draw(rode, 130, 3);
    const fresh = draw(await freshTrack(), 130, 3);
    for (const object of ["parcel", "parcel_shadow", "comet"] as const) {
      for (const field of ["x", "y", "z", "scale"] as const) expect(back(object, field)).toBe(fresh(object, field));
    }
  });

  test("launch-night: a drag out of a delta block and back restarts the block's clock at 0", async () => {
    // fw_a's block turns on at position 150. Ride past it, drag back to 100 (off: the shell sits below the
    // road, hidden), then forward to 160: the clock `delta time` begins at the frame of the return.
    const track = await freshTrack();
    for (let i = 0; i < 1000; i++) draw(track, Math.min(200, (12 * i) / 60), i / 60);
    const off = draw(track, 100, 20);
    expect([off("fw_a.shell", "y"), off("fw_a.shell", "scale")]).toEqual([-5, 0]);
    expect(draw(track, 160, 21)("fw_a.shell", "y")).toBe(0);
    expect(draw(track, 160, 22)("fw_a.shell", "y")).toBeCloseTo(Math.sqrt(19.6 * 22) - 4.9, 4);
  });
});

// ---- Phase 3: the eight curves ----

const curve = (id: string): CurveDef => CURVES.find((entry) => entry.id === id) ?? expect.unreachable(`no card named ${id}`);
const excerptText = (id: string) => readFileSync(join(CURVE_SAMPLES, `${id}.moveby`), "utf8");

/// What is wrong with one card, as lines of text. An empty list is a card that is whole: its excerpt shows the
/// lines that it names, those lines hold its needle, every plotted object is declared there, the excerpt's
/// header cites the file and a range that holds the cited line, and the prose holds no typed number. The digit
/// guard catches `3`, not `three`: a number written as a word is pinned by a test of its own (see "Eight" and
/// "Twelve" below).
function problems(def: CurveDef, text: string): string[] {
  const found: string[] = [];
  const lines = text.split("\n");
  const [from, to] = def.show;
  if (!(1 <= from && from <= to && to <= lines.length)) found.push(`show ${from}..${to} is outside the ${lines.length} lines`);
  else if (!lines.slice(from - 1, to).join("\n").includes(def.needle)) found.push(`lines ${from}..${to} do not hold ${JSON.stringify(def.needle)}`);
  for (const entry of def.series) if (!new RegExp(`^object ${entry.object} =`, "m").test(text)) found.push(`no \`object ${entry.object} =\``);
  const header = /: (\S+) lines ([\d, -]+)\./.exec(lines[0]!);
  if (!header) found.push("the header does not cite a file and its lines");
  else {
    const ranges = header[2]!.split(", ").map((range) => range.split("-").map(Number) as [number, number?]);
    if (header[1] !== def.source.file) found.push(`the header cites ${header[1]}, the card cites ${def.source.file}`);
    if (!ranges.some(([a, b = a]) => a <= def.source.line && def.source.line <= b)) found.push(`line ${def.source.line} is in no range of ${header[2]}`);
  }
  for (const field of ["title", "prose", "without"] as const) if (/\d/.test(def[field])) found.push(`the ${field} holds a digit: a number on a card comes from the plot`);
  return found;
}

/// The value of one property after one frame.
const valueAt = (instance: any, object: string, prop: string, position: number, time = 0): number => instance.draw({ position, time })[object][prop];

describe("showcase", () => {
  let sampled: SampledCurves;
  beforeAll(async () => {
    sampled = await sampleCurves();
  });
  const series = (id: string, name: string) => sampled[id]!.series[name]!;
  const at = (id: string, x: number) => {
    const found = sampled[id]!.x.indexOf(x);
    if (found < 0) throw new Error(`${id}: no sample at ${x}`);
    return found;
  };

  test("curves: every card names a file that exists", () => {
    const excerpts = readdirSync(CURVE_SAMPLES).filter((name) => name.endsWith(".moveby"));
    expect(excerpts.map((name) => name.replace(/\.moveby$/, "")).sort()).toEqual(CURVES.map((entry) => entry.id).sort());
    // The home page shows three of these cards and /showcase/ the other five (landing.test.mts): this pins the sum.
    expect(CURVES).toHaveLength(8);
    for (const lib of ["lib/fn.moveby", "lib/engine.moveby"]) expect(existsSync(join(CURVE_SAMPLES, lib))).toBe(true);
    for (const def of CURVES) expect({ id: def.id, problems: problems(def, excerptText(def.id)) }).toEqual({ id: def.id, problems: [] });
  });

  test("curves: the card check has teeth", () => {
    // Break one card in each way that `problems` claims to catch.
    const def = curve("log_1");
    const text = excerptText("log_1");
    expect(problems(def, text)).toEqual([]);
    expect(problems({ ...def, needle: "no such text" }, text)).toHaveLength(1);
    expect(problems({ ...def, show: [1, 9999] }, text)).toHaveLength(1);
    expect(problems({ ...def, series: [{ name: "x", object: "ghost", prop: "s" }] }, text)).toHaveLength(1);
    expect(problems({ ...def, source: { ...def.source, line: 1 } }, text)).toHaveLength(1);
    expect(problems({ ...def, source: { ...def.source, file: "other.moveby" } }, text)).toHaveLength(1);
    expect(problems({ ...def, prose: `${def.prose} It takes 3 s.` }, text)).toHaveLength(1);
    expect(problems({ ...def, without: "a loop of 3 steps" }, text)).toHaveLength(1);
  });

  test("curves: the package bundles the compiler that the sampler loads", async () => {
    expect(existsSync(COMPILER)).toBe(true);
    const language: any = await import(COMPILER);
    for (const name of ["compileSource", "toWasm", "loadWasm"]) expect(typeof language[name]).toBe("function");
  });

  test("curves: curves.json is what the sampler makes now", () => {
    // The page reads this file. A stale file is a page that shows old numbers over new text.
    expect(existsSync(CURVES_JSON)).toBe(true);
    expect(JSON.parse(readFileSync(CURVES_JSON, "utf8"))).toEqual(sampled);
    for (const def of CURVES) {
      expect(Object.keys(sampled[def.id]!.series)).toEqual(def.series.map((entry) => entry.name));
      expect(sampled[def.id]!.x).toHaveLength(def.sweep.steps + 1);
      for (const values of Object.values(sampled[def.id]!.series)) expect(values).toHaveLength(def.sweep.steps + 1);
    }
  });

  test("curves: sampling twice gives the same numbers", async () => {
    expect(await sampleCurves()).toEqual(sampled);
  });

  test("curves: log_1 lands at 0 within 0.01 m", () => {
    // The spring ends at the frame where `t` is 3: position 220. It starts at the declared height of 10.
    const height = series("log_1", "elevationM");
    expect(height[at("log_1", 205)]).toBe(10);
    expect(Math.abs(height[at("log_1", 220)]!)).toBeLessThan(0.01);
    // No speed left: one metre before the end, the height is within 0.01 of the end, and the clock is stopped.
    expect(Math.abs(height[at("log_1", 219)]! - height[at("log_1", 220)]!)).toBeLessThan(0.01);
    expect(Math.abs(height[at("log_1", 225)]! - height[at("log_1", 220)]!)).toBeLessThan(1e-3);
  });

  test("curves: log_1 misses the road when the constant changes", async () => {
    // The constant c gives a final height of 10 - 4.9 c^2. It is 0 for c = sqrt(10 / 4.9) = 1.4285714286.
    const def = curve("log_1");
    const text = excerptText("log_1");
    for (const [c, outcome] of [["1.2", "short"], ["1.7", "through"]] as const) {
      const changed = text.replace("1.4285714286", c);
      expect(changed).not.toBe(text);
      const height = sweepOf(def, await loadExcerpt(def, changed)).series.elevationM!;
      if (outcome === "short") expect(height.at(-1)).toBeGreaterThan(1);
      else expect(Math.min(...height)).toBeLessThan(-1);
    }
  });

  test("curves: parcel_1 peaks at 32", () => {
    // It starts at 12 m, and `calc_projectile_v_to_peak_at(20)` asks for a peak 20 m above the start.
    const height = series("parcel_1", "elevationM");
    expect(height[0]).toBe(12);
    expect(Math.max(...height)).toBeCloseTo(12 + 20, 2);
    expect(Math.min(...height)).toBeCloseTo(0, 2);
  });

  test("curves: tiger_teaching hops to 30, then the bounces follow their envelope", () => {
    // Bounce k peaks where tan(6t) = 5 (the envelope exp(-1.2t) tilts the peak early): 6t = atan(5) + k pi, and
    // the height is 6 + 15 exp(-1.2 t) sin(atan(5)), with sin(atan(5)) = 5 / sqrt(26).
    const found = peaks(series("tiger_teaching", "elevationM"));
    expect(found).toHaveLength(4);
    expect(found[0]).toBeCloseTo(30, 1);
    for (const k of [0, 1, 2]) {
      const t = (Math.atan(5) + k * Math.PI) / 6;
      expect(found[k + 1]).toBeCloseTo(6 + 15 * Math.exp(-1.2 * t) * (5 / Math.sqrt(26)), 1);
    }
    expect(found).toEqual([...found].sort((a, b) => b - a));
  });

  test("curves: tiger_teaching has a step at the seam, where the hop ends above the bounce's start", async () => {
    // The hop ends at v T - 4.9 T^2 with v = sqrt(2 g 30) and T = 4.6408941376. The bounce starts at 6.
    const instance = await loadExcerpt(curve("tiger_teaching"));
    const T = 4.6408941376;
    const hopEnd = Math.sqrt(2 * 9.8 * 30) * T - 4.9 * T * T;
    expect(valueAt(instance, "tiger_teaching", "elevationM", 19.9999)).toBeCloseTo(hopEnd, 2);
    expect(valueAt(instance, "tiger_teaching", "elevationM", 20)).toBe(6);
    expect(hopEnd - 6).toBeGreaterThan(0.9);
  });

  test("curves: rust_lang starts at its spot, dashes in a line, and orbits at radius 1", async () => {
    const [lateral, along] = [series("rust_lang", "lateral"), series("rust_lang", "s")];
    const x = sampled.rust_lang!.x;
    expect([lateral[0], along[0]]).toEqual([-40, 25]);
    // The dash (positions 12.2963 to 26.4238) is `motion_linear` in both axes: the points lie on one line.
    const dash = x.map((_, i) => i).filter((i) => x[i]! >= 13 && x[i]! <= 26);
    const [i0] = dash;
    for (const i of dash) {
      const cross = (lateral[i]! - lateral[i0!]!) * 4.3657789147 - (along[i]! - along[i0!]!) * 7.4040912838;
      expect(Math.abs(cross)).toBeLessThan(0.01);
    }
    // The orbit (from 58.6461) circles (-1.75, position + 10.5914901499) at radius 1.
    const orbit = x.map((_, i) => i).filter((i) => x[i]! >= 58.65);
    expect(orbit.length).toBeGreaterThan(100);
    for (const i of orbit) expect(Math.hypot(lateral[i]! + 1.75, along[i]! - x[i]! - 10.5914901499)).toBeCloseTo(1, 3);
  });

  test("curves: rust_lang falls under gravity in a property that the plot does not show", async () => {
    // `motion_projectile(16, 0, t)` with t from 0 to 1.5649215929: 16 - 4.9 t^2 at the end.
    const def = curve("rust_lang");
    expect(def.series.map((entry) => entry.prop)).not.toContain("elevationM");
    const shown = sweepOf({ ...def, series: [{ name: "up", object: "rust_lang", prop: "elevationM" }] }, await loadExcerpt(def)).series.up!;
    expect(shown[0]).toBe(16);
    expect(shown.at(-1)).toBeCloseTo(16 - 4.9 * 1.5649215929 ** 2, 3);
    shown.forEach((value, i) => i && expect(value).toBeLessThanOrEqual(shown[i - 1]!));
  });

  test("curves: light rises to 16.4082 on its first arc, then to 16.4082 + 20^2 / (2 g) on its second", async () => {
    const instance = await loadExcerpt(curve("light"));
    // The first arc: -4 + v^2 / (2 g) at its apex (t = 2.04081632653 is position 35).
    const apex = -4 + 20 ** 2 / (2 * 9.8);
    expect(apex).toBeCloseTo(16.4082, 3);
    expect(valueAt(instance, "light", "elevationM", 35)).toBeCloseTo(apex, 3);
    // The join: no step, a fresh kick in the slope only.
    const [before, after] = [valueAt(instance, "light", "elevationM", 34.999), valueAt(instance, "light", "elevationM", 35.001)];
    expect(Math.abs(after - before)).toBeLessThan(0.02);
    expect(Math.max(...series("light", "elevationM"))).toBeCloseTo(16.4082 + 20 ** 2 / (2 * 9.8), 2);
  });

  test("curves: minutes_hand ends on exactly 12 turns and never overshoots", () => {
    const roll = series("minutes_hand", "rollDeg");
    // The card's title says "Twelve turns": this pins the word to the number.
    expect(curve("minutes_hand").title).toStartWith("Twelve");
    expect(roll.at(-1)).toBeCloseTo(-12 * 360, 2);
    expect(Math.min(...roll)).toBe(roll.at(-1)!);
    roll.forEach((value, i) => i && expect(value).toBeLessThanOrEqual(roll[i - 1]!));
  });

  test("curves: chaos swerves from -45 to 20 at three different places, the same on every run", async () => {
    const places: number[] = [];
    for (const name of ["deploy_1", "deploy_2", "deploy_3"]) {
      const lateral = series("chaos", name);
      expect([lateral[0], lateral.at(-1)]).toEqual([-45, 20]);
      lateral.forEach((value, i) => i && expect(value).toBeGreaterThanOrEqual(lateral[i - 1]!));
      places.push(sampled.chaos!.x[lateral.findIndex((value) => value >= 0)]!);
    }
    for (const [a, b] of [[0, 1], [0, 2], [1, 2]] as const) expect(Math.abs(places[a]! - places[b]!)).toBeGreaterThan(1);
    // No history: the same position gives the same value after a different drive order.
    const instance = await loadExcerpt(curve("chaos"));
    const first = valueAt(instance, "deploy_2", "lateral", 50);
    valueAt(instance, "deploy_2", "lateral", 5);
    expect(valueAt(instance, "deploy_2", "lateral", 50)).toBe(first);
  });

  test("curves: crossing starts its clock at the frame where the road arms it", async () => {
    // The trigger is `men_crossing_the_road.s - 15` = -0.5 m. Ride at -10 m (off) with the clock at 100 s, then
    // at 5 m (on) with the clock still at 100 s: `delta time` is 0 there, not 100.
    const instance = await loadExcerpt(curve("crossing"));
    expect(valueAt(instance, "art_crossing_the_road", "lateral", -10, 100)).toBe(-8);
    expect(valueAt(instance, "art_crossing_the_road", "lateral", 5, 100)).toBeCloseTo(-8, 6);
    // The art group takes 2 x 2.897 s and the men group 3 x 2.897 s.
    const art = valueAt(instance, "art_crossing_the_road", "lateral", 5, 100 + 2 * 2.897);
    const men = valueAt(instance, "men_crossing_the_road", "lateral", 5, 100 + 2 * 2.897);
    expect(art).toBeCloseTo(10, 2);
    expect(men).toBeLessThan(10 - 0.01);
    expect(valueAt(instance, "men_crossing_the_road", "lateral", 5, 100 + 3 * 2.897)).toBeCloseTo(10, 2);
    // The sampled sweep rides the same two arms from -8 to 10.
    for (const name of ["men", "art"]) expect([series("crossing", name)[0], series("crossing", name).at(-1)]).toEqual([-8, 10]);
  });
});
