// The lighting page (site-lighting Phase 2): the steps show the lines that they name, the worked example holds the
// numbers that follow from the shader's formula, and the built page is in the nav, in the layer table, and in the
// pages that the lit package made wrong. The drawing itself is the Chrome check (`lighting: ok`).
import { describe, expect, test } from "bun:test";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { SAMPLES } from "../scripts/samples.mts";
import { AMBIENT, LAMP, ROAD, SIDES, WINDOWS, lightAt, reachSquared, roadAt } from "../src/lib/lighting.ts";
import { page, routes } from "./built.mts";

const SCENE = join(SAMPLES, "lighting/night-ride/scene.moveby");

/// The text of a window of the scene file: its lines, as the page's `Sample` cuts them.
const window = ([from, to]: [number, number]) => readFileSync(SCENE, "utf8").split("\n").slice(from - 1, to);

describe("lighting", () => {
  test("each step shows the lines that it names", () => {
    const shown = Object.fromEntries(Object.entries(WINDOWS).map(([step, lines]) => [step, window(lines)]));
    // The ambient step: the comment, then the three fields of the ambient colour.
    expect(shown.ambient![0]).toStartWith("// The ambient colour");
    expect(shown.ambient!.slice(-3).map((line) => line.split(" =")[0])).toEqual([
      "out field ambient_r",
      "out field ambient_g",
      "out field ambient_b",
    ]);
    // The lamp step: one whole light() block, with its glow.
    expect(shown.lamp![0]).toStartWith("// A lamp shines");
    expect(shown.lamp![2]).toStartWith("object lamp_1 = light()");
    expect(shown.lamp!.at(-1)).toBe("}");
    expect(shown.lamp!.join("\n")).toContain("glow = 10 halo");
    // The beam step: one whole light() block that writes yaw, pitch and cone.
    expect(shown.beam![0]).toStartWith("// A searchlight");
    expect(shown.beam!.at(-1)).toBe("}");
    expect(shown.beam!.join("\n")).toContain("yaw = time, pitch = 0.6, cone = 0.35");
    // The images step: the comment and one pole, and nothing of a light.
    expect(shown.images![0]).toStartWith("// The poles and the trees");
    expect(shown.images![1]).toStartWith("object pole_1 = image(");
    expect(shown.images!.at(-1)).toBe("}");
  });

  test("the numbers of the page follow from the formula", () => {
    // reach = 1 - (distance / radius)², with the distance² = height² + side². Each fraction is worked by hand:
    // (1 - 25/169)² = (144/169)², and so on. (5, 12, 13) is a right triangle, so the pool ends at 12 m exactly.
    expect(LAMP).toEqual({ height: 5, radius: 13 });
    expect(Math.hypot(LAMP.height, 12)).toBe(LAMP.radius);
    expect(reachSquared(0)).toBeCloseTo((144 / 169) ** 2, 12);
    expect(reachSquared(6)).toBeCloseTo((108 / 169) ** 2, 12);
    expect(reachSquared(9)).toBeCloseTo((63 / 169) ** 2, 12);
    expect(reachSquared(12)).toBe(0);
    // light = ambient + reach², road = grey × light.
    expect(lightAt(6)).toBeCloseTo(AMBIENT + (108 / 169) ** 2, 12);
    expect(roadAt(6)).toBeCloseTo(ROAD * (AMBIENT + (108 / 169) ** 2), 12);
    expect(roadAt(12)).toBeCloseTo(AMBIENT * ROAD, 12);
  });

  test("the built page draws the numbers, the steps and the live scene", () => {
    expect(routes()).toContain("/lighting/");
    const html = page("/lighting/");
    for (const side of SIDES) {
      expect(html).toContain(`${AMBIENT} + ${reachSquared(side).toFixed(3)} = ${lightAt(side).toFixed(3)}`);
      expect(html).toContain(`${ROAD} × ${lightAt(side).toFixed(3)} = ${roadAt(side).toFixed(3)}`);
    }
    for (const id of ["finished", "pixel", "ambient", "lamps", "beams", "halos", "layer", "limits", "errors"]) {
      expect(html).toContain(`id="${id}"`);
    }
    // The playground of the page is the lit variant, and the step with the code shows the page's own list.
    expect(html).toContain('data-variant="night-ride"');
    expect(html).toContain("lighting({ maxLights: 8 })");
    // Four codes, each linked to the error table.
    for (const code of ["LAYER_UNLISTED", "LAYER_MISSING", "LIGHTING_MAX", "LIGHTING_CAPACITY"]) {
      expect(html).toContain(`href="/reference/errors/#${code}"`);
    }
    // The files that the page shows are in the folder.
    for (const file of ["scene.moveby", "main.ts", "variant.json", "road.json"]) {
      expect(existsSync(join(SAMPLES, "lighting/night-ride", file))).toBe(true);
    }
  });

  test("the nav, the layer table and the pages that light made wrong all know light", () => {
    expect(page("/quick-start/")).toContain('href="/lighting/"');
    expect(page("/quick-start/")).toContain("<code>lighting()</code>");
    expect(page("/language/")).toContain("<code>ambient_r</code>");
    expect(page("/language/")).toContain('href="/lighting/"');
    // Every page that has the side navigation lists the page. (The home page has the top bar only.)
    const withNav = routes().filter((route) => page(route).includes('class="sidenav'));
    expect(withNav.length).toBeGreaterThanOrEqual(8);
    for (const route of withNav) expect({ route, nav: page(route).includes('href="/lighting/"') }).toEqual({ route, nav: true });
    // No page says that the camera has the only two out fields.
    for (const route of routes()) expect({ route, old: /camera_x or camera_y/.test(page(route)) }).toEqual({ route, old: false });
  });
});
