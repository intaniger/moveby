// The playground's variants (docs-site Phase 3): each one's manifest agrees with what `moveby build` wrote
// for its scene, and its track is published for the page to fetch. The drawing itself is the Chrome
// check, `bun run apps/site/scripts/check.mts`.
import { describe, expect, test } from "bun:test";
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { TRACKS, buildSample, findNode, publishVariant, variantFolders, variantId } from "../scripts/samples.mts";

describe("playground", () => {
  const folders = variantFolders();
  const node = findNode();

  test("there are at least two variants, the Quick Start first among the samples", () => {
    expect(folders.length).toBeGreaterThanOrEqual(2);
    expect(folders.map(variantId)).toContain("quick-start");
  });

  test("each manifest names the scene's dynamic inputs and assets, and no others", () => {
    for (const folder of folders) {
      expect(buildSample(folder, node).exitCode).toBe(0);
      const manifest = JSON.parse(readFileSync(join(folder, "variant.json"), "utf8"));

      // The dynamic inputs: the keys of `SceneDynamic` in the type the build wrote, in its order.
      const types = readFileSync(join(folder, "track.d.ts"), "utf8");
      const body = /interface SceneDynamic \{([^}]*)\}/.exec(types)![1]!;
      const declared = [...body.matchAll(/^\s*(\w+): number;/gm)].map((match) => match[1]);
      expect(manifest.inputs.map((input: { name: string }) => input.name)).toEqual(declared);

      // The assets: every `moveby.asset.<name>` the scene binds, once.
      const scene = readFileSync(join(folder, "scene.moveby"), "utf8");
      const bound = [...new Set([...scene.matchAll(/moveby\.asset\.(\w+)/g)].map((match) => match[1]))].sort();
      expect(manifest.assets.map((asset: { name: string }) => asset.name).sort()).toEqual(bound);

      // The slider kinds carry the range the page needs.
      for (const input of manifest.inputs) {
        if (input.kind === "slider") {
          expect(input.min).toBeLessThan(input.max);
          expect(input.step).toBeGreaterThan(0);
        } else {
          expect(["position", "clock"]).toContain(input.kind);
        }
      }
    }
  });

  test("a variant lists lighting() exactly when its scene writes a light value", () => {
    // A light value: a `light()` object, or an `ambient_*` or `sky_*` out field. The scene may keep its objects in
    // files that it imports, so every `.moveby` file of the folder counts. The Playground lists `lighting()` for a
    // flagged variant only: a lit track without it is LAYER_UNLISTED, and an unlit track with it is LAYER_MISSING.
    const WRITES_LIGHT = /\blight\s*\(|\bout\s+field\s+(?:ambient|sky)_[rgb]\b/;
    for (const folder of folders) {
      const manifest = JSON.parse(readFileSync(join(folder, "variant.json"), "utf8"));
      const writes = readdirSync(folder)
        .filter((name) => name.endsWith(".moveby"))
        .some((name) => WRITES_LIGHT.test(readFileSync(join(folder, name), "utf8")));
      expect({ id: variantId(folder), lighting: manifest.lighting === true }).toEqual({
        id: variantId(folder),
        lighting: writes,
      });
    }
    // The track of this plan is lit, so the rule has a variant that bites.
    expect(folders.map(variantId)).toContain("night-ride");
  });

  test("the build publishes each variant's track and scene module", () => {
    for (const folder of folders) {
      publishVariant(folder);
      for (const name of ["track.bin", "scene.wasm"]) {
        const file = join(TRACKS, variantId(folder), name);
        expect(existsSync(file)).toBe(true);
        expect(statSync(file).size).toBe(statSync(join(folder, name)).size);
      }
    }
  });
});
