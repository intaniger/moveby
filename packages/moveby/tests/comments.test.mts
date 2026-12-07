// The Phase 3 gate: the packed files hold no `.claude/` path and no person's name (coupling k,
// decision 7). The scan covers every text file of the tarball — the page bundle keeps the shaders'
// comments as string constants, the declarations keep their doc comments, and the command bundle
// keeps what its sources said, so a citation that reaches any of them is a shipped one.
import { describe, expect, test } from "bun:test";
import { packed, packedText } from "./tarball.mts";

const TEXT_SUFFIXES = [".js", ".cjs", ".mjs", ".d.ts", ".json", ".md", ".txt"];

describe("shipped", () => {
  test("no .claude/ path and no person name in the packed files", () => {
    const texts = packed.files.filter((path) => TEXT_SUFFIXES.some((suffix) => path.endsWith(suffix)));
    // The scan has a subject: a tarball with no text files would pass it vacuously.
    expect(texts.length).toBeGreaterThan(10);
    for (const path of texts) {
      const text = packedText(path);
      expect(text, path).not.toMatch(/\.claude\//);
      expect(text, path).not.toContain("Tiger");
    }
  });
});
