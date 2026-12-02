// The facts of the command page, run against the installed command: its usage text, its exit status, and
// where `--out` writes.
import { describe, expect, test } from "bun:test";
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { MOVEBY_BIN, SAMPLES, findNode } from "../scripts/samples.mts";

const node = findNode();
const run = (args: string[], cwd: string) => {
  const result = Bun.spawnSync([node, MOVEBY_BIN, ...args], { cwd });
  return { exitCode: result.exitCode, output: result.stdout.toString() + result.stderr.toString() };
};

describe("cli", () => {
  test("no arguments: the usage text of the command page, exit 2", () => {
    const result = run(["build"], SAMPLES);
    expect(result.exitCode).toBe(2);
    expect(result.output).toBe(readFileSync(join(SAMPLES, "cli/usage.txt"), "utf8"));
  });

  test("a file that cannot be read: exit 2", () => {
    expect(run(["build", "nope.moveby", "road.json"], join(SAMPLES, "quick-start")).exitCode).toBe(2);
  });

  test("--out writes the three files into the folder, and none beside the scene", () => {
    const folder = join(SAMPLES, "quick-start/smallest-road");
    const out = mkdtempSync(join(tmpdir(), "site-cli-"));
    try {
      rmSync(join(folder, "track.bin"), { force: true });
      const result = run(["build", "scene.moveby", "road.json", "--out", out], folder);
      expect(result.exitCode).toBe(0);
      for (const name of ["track.bin", "scene.wasm", "track.d.ts"]) expect(existsSync(join(out, name))).toBe(true);
      expect(existsSync(join(folder, "track.bin"))).toBe(false);
    } finally {
      rmSync(out, { recursive: true, force: true });
    }
  });
});
