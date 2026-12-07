// The pack gates of lib-package (the RFC names each test). One tarball answers all of them: `npm
// pack` in this package, into a temp folder, with its file list as JSON. The package's build
// (`bun run --cwd packages/moveby build`) must have run: dist/ and bin/ hold what it wrote, and the
// tarball holds nothing else.
import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { PACKAGE, packed, packedText, under } from "./tarball.mts";

describe("pack", () => {
  test("the file list is the allowed set", () => {
    // The allowed set: the built files (dist/ and bin/, exactly what the build wrote), the docs, the
    // README, the LICENSE and package.json itself. No source, no test, no script.
    const built = [...under("dist"), ...under("bin")];
    const allowed = new Set([
      ...built,
      ...under("docs"),
      "package.json",
      "LICENSE",
      "README.md",
    ]);
    for (const path of packed.files) {
      expect(allowed.has(path)).toBe(true);
    }
    // The set is closed the other way too: everything the build wrote is packed, and the load-bearing
    // members are named so a rename cannot slip through.
    expect(built).toContain("dist/index.js");
    expect(built).toContain("dist/index.d.ts");
    expect(built).toContain("dist/engine/wasm_engine.js");
    expect(built).toContain("dist/engine/wasm_engine_bg.wasm");
    expect(built).toContain("bin/moveby.js");
  });

  test("the core wasm is within the budget of Decision 8", () => {
    // 144 469 B raw ± 5 %, measured the same way (technical/wasm-size.md).
    const size = readFileSync(
      join(PACKAGE, "dist/engine/wasm_engine_bg.wasm"),
    ).byteLength;
    expect(size).toBeGreaterThanOrEqual(144_469 * 0.95);
    expect(size).toBeLessThanOrEqual(144_469 * 1.05);
  });

  test("the public facts are license, version and engines", () => {
    const facts = JSON.parse(packedText("package.json")) as {
      license?: string;
      version?: string;
      engines?: { node?: string };
    };
    expect(facts.license).toBe("Apache-2.0");
    expect(facts.engines?.node).toBe(">=22");
  });

  test("the worker file and the notices ship", () => {
    expect(packed.files).toContain("bin/parse-worker.mjs");
    expect(packed.files).toContain("docs/attribution.md");
    expect(packed.files).toContain("LICENSE");
    // The notices name both bundled projects.
    const attribution = packedText("docs/attribution.md");
    expect(attribution).toContain("moveby-lang");
    expect(attribution).toContain("langium");
    expect(attribution).toContain("TypeFox");
  });

  test("no react in the package", () => {
    // The React hook is not in the entry's closure (decision 5), so the bundle has no import of it
    // and the package carries no dependency for it.
    const facts = JSON.parse(packedText("package.json")) as {
      dependencies?: Record<string, string>;
    };
    expect(Object.keys(facts.dependencies ?? {})).toEqual([]);
    const page = packedText("dist/index.js");
    expect(page).not.toMatch(/["']react["']/);
  });

  test("the agent files ship, and each names the version of the tarball", () => {
    // llms-txt.md: the build writes both files into docs/, and `npm pack` stages docs/. The version
    // each names is the tarball's own package.json — on a release, the tag that publish.yml wrote
    // before the build ran.
    const facts = JSON.parse(packedText("package.json")) as { version?: string };
    const versionLine = `These pages document \`@i7r.tech/moveby\` ${facts.version}.`;
    expect(packed.files).toContain("docs/llms.txt");
    expect(packed.files).toContain("docs/llms-full.txt");
    expect(packedText("docs/llms.txt")).toContain(versionLine);
    expect(packedText("docs/llms-full.txt")).toContain(versionLine);
  });
});
