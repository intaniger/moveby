// The gate of "every sample is a file" (docs-site Phase 1): each scene and road builds with the
// installed package's `moveby build`, and each TypeScript sample type-checks against the installed
// package's declarations. A sample that drifts from the published library turns one of these red.
// Needs Node 22 or later (see scripts/samples.mts).
import { describe, expect, test } from "bun:test";
import { existsSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { asset, loadTrack } from "@i7r.tech/moveby";
import { SAMPLES, SITE, buildSample, failingFolders, findNode, sampleFolders } from "../scripts/samples.mts";

const TSC = join(SITE, "node_modules/typescript/bin/tsc");

/// `tsc --noEmit` over the samples' own tsconfig, with the site's pinned TypeScript.
function typeCheck(): { exitCode: number; output: string } {
  const run = Bun.spawnSync([process.execPath, TSC, "-p", join(SAMPLES, "tsconfig.json")], { cwd: SITE });
  return { exitCode: run.exitCode ?? 1, output: run.stdout.toString() + run.stderr.toString() };
}

describe("samples", () => {
  const node = findNode();

  test("every scene and road builds", () => {
    const folders = sampleFolders();
    expect(folders.length).toBeGreaterThanOrEqual(4);
    for (const folder of folders) {
      const result = buildSample(folder, node);
      expect({ folder, ...result }).toMatchObject({ exitCode: 0 });
      for (const name of ["track.bin", "scene.wasm", "track.d.ts"]) {
        expect(statSync(join(folder, name)).size).toBeGreaterThan(0);
      }
    }
  });

  test("every failing sample fails with the line its page shows", () => {
    const folders = failingFolders();
    expect(folders.length).toBeGreaterThanOrEqual(1);
    for (const folder of folders) {
      const result = buildSample(folder, node);
      expect(result.exitCode).toBe(1);
      const expected = readFileSync(join(folder, "expected.txt"), "utf8").trimEnd();
      // The command's last line is a summary with the time of day; the diagnostic is the line before it.
      const diagnostics = result.output.split("\n").filter((line) => line !== "" && !/^\d\d:\d\d:\d\d /.test(line));
      expect(diagnostics[0]).toBe(expected);
      // A failed build leaves no output behind.
      expect(existsSync(join(folder, "track.bin"))).toBe(false);
    }
  });

  test("every TypeScript sample type-checks", () => {
    // The scenes build first: each sample imports the `track.d.ts` that its scene's build wrote.
    for (const folder of sampleFolders()) expect(buildSample(folder, node).exitCode).toBe(0);
    const result = typeCheck();
    expect(result.output).toBe("");
    expect(result.exitCode).toBe(0);
  });

  test("the type check bites: a draw call that drops a declared input is an error", () => {
    // The check above is only worth its green if a drifted sample turns it red. This one drifts on purpose:
    // the Quick Start scene declares `position`, and the call does not pass it.
    const drifted = join(SAMPLES, "quick-start/zz-drifted.ts");
    writeFileSync(
      drifted,
      [
        'import { createScene, loadTrack } from "@i7r.tech/moveby";',
        'import type { SceneDynamic } from "./track";',
        "declare const bytes: Uint8Array<ArrayBuffer>;",
        "const scene = createScene<SceneDynamic>(document.createElement('canvas'), await loadTrack(bytes, bytes), []);",
        "scene.draw({});",
      ].join("\n"),
    );
    try {
      const result = typeCheck();
      expect(result.exitCode).not.toBe(0);
      expect(result.output).toContain("zz-drifted.ts");
      expect(result.output).toContain("'position'");
    } finally {
      rmSync(drifted);
    }
  });

  test("language/when: tree_1 ends its turn at tau/4", async () => {
    // The sample's WHEN turns tree_1.yaw over `0..2` of delta time and holds at each end
    // (ride `moveby-lang.langium:150`). The engine's record holds what the scene wrote; that the
    // installed engine reads it as radians is what the version pin carries.
    const folder = join(SAMPLES, "language/when");
    expect(buildSample(folder, node).exitCode).toBe(0);
    const bytes = (name: string) => new Uint8Array(readFileSync(join(folder, name)));
    const track = await loadTrack(bytes("track.bin"), bytes("scene.wasm"), {
      // The scene imports the package's `tree`; the cell and size follow the engine fixtures'
      // own `TREE` (packages/engine-binding/tests/scene-fixtures.mts).
      assets: [asset("tree", { cell: 0, width: 6, height: 3 })],
    });
    track.draw({ position: 45, time: 1 }); // the WHEN turns true here: delta time starts.
    track.draw({ position: 45, time: 4 }); // delta time is 3, past the turn's 2: it holds its end.
    // The value block holds 2 camera slots, then 2 per asset, then 9 per object (x, y, z, yaw, …).
    // The sample has one asset and one object, so yaw sits at 2 + 2 + 3.
    const block = track.engine.value_view();
    expect(block[2 + 2 + 3]).toBeCloseTo(Math.PI / 2);
  });
});
