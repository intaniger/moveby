// site-view-distance Phase 1: the built Quick Start sample carries `viewDistance` from its
// road.json into the installed engine. The far edge of the depth bounds is the camera depth over
// 250.25 m — the sample's 250 plus the engine's 0.25 m margin. What this test cannot see, a page's
// own `viewDistance` winning over the track's, the version pin carries (site-view-distance.md).
import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { asset, ERROR_MESSAGES, loadTrack } from "@i7r.tech/moveby";
import { SITE } from "../scripts/samples.mts";

const SAMPLE = join(SITE, "samples/quick-start");
const bytes = (name: string) => new Uint8Array(readFileSync(join(SAMPLE, name)));

describe("view-distance", () => {
  test("the built quick-start sample draws to 250.25 m, and the installed package states the rule", async () => {
    // The sample's own load inputs (samples/quick-start/main.ts).
    const track = await loadTrack(bytes("track.bin"), bytes("scene.wasm"), {
      assets: [asset("tree", { cell: 0, width: 6, height: 9 })],
    });
    const CAMERA_DEPTH = 1 / 3.732051;
    // The far edge. The default (200 m) would sit 25 % further out: the assertion bites on a
    // sample without the key.
    expect(track.engine.depth_bounds()[1]).toBeCloseTo(CAMERA_DEPTH / 250.25, 8);
    // The code that guards the setting, as the installed package states it.
    expect(ERROR_MESSAGES.VIEW_DISTANCE).toContain("The view distance must be a number above 0");
  });
});
