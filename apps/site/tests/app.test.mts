// The Vite page (docs-integrator-gaps Phase 2): each code block it shows is a file under `samples/app/`. The samples
// test builds the scene there and type-checks the TypeScript.
import { describe, expect, test } from "bun:test";
import { readFileSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";
import { SAMPLES } from "../scripts/samples.mts";
import { page, unescapeHtml } from "./built.mts";

/// The text of every file under `samples/app/`, without its last newline, as a code block shows it.
function files(folder = join(SAMPLES, "app")): string[] {
  return readdirSync(folder).flatMap((name) => {
    const path = join(folder, name);
    if (statSync(path).isDirectory()) return files(path);
    return [readFileSync(path, "utf8").replace(/\n$/, "")];
  });
}

describe("app", () => {
  test("every code block on the page comes from a sample file", () => {
    const blocks = [...page("/vite/").matchAll(/<pre><code>([\s\S]*?)<\/code><\/pre>/g)].map((match) =>
      // The highlighter wraps tokens in spans, and Svelte marks its own insertions with comments.
      unescapeHtml(match[1]!.replace(/<!--[\s\S]*?-->/g, "").replace(/<\/?span[^>]*>/g, "")),
    );
    expect(blocks.length).toBeGreaterThanOrEqual(5);
    const samples = files();
    expect(blocks.filter((block) => !samples.includes(block))).toEqual([]);
  });
});
