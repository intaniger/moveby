// The events of the dictionary (site-analytics Phase 3): each builder, the call sites that reach the built JS, and the
// rule that no capture runs on the playground's frame path.
import { describe, expect, test } from "bun:test";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { SITE } from "../scripts/samples.mts";
import {
  codeCopyEvent,
  faultEvent,
  installCopyEvent,
  playgroundLayersEvent,
  playgroundVariantEvent,
} from "../src/lib/analytics-core.ts";
import { BUILD, page } from "./built.mts";

/// The event of each builder, with a value for each argument.
const SITE_EVENTS = [
  installCopyEvent("copied"),
  codeCopyEvent("main.ts", "fallback"),
  playgroundVariantEvent("switchbacks"),
  playgroundLayersEvent(["road", "sky"]),
  faultEvent({ code: "WEBGL_UNSUPPORTED" }),
];

describe("analytics", () => {
  test("faultEvent sends the code and never the message", () => {
    // The two shapes that `report()` of `Playground.svelte` makes: a `MovebyError`, and any other error.
    const library = { code: "WEBGL_UNSUPPORTED", message: "this browser has no WebGL: secret-library-text" };
    const other = { code: "PLAYGROUND", message: String(new Error("secret-error-text /Users/someone/path")) };
    expect(faultEvent(library)).toEqual({ event: "playground_fault", properties: { code: "WEBGL_UNSUPPORTED" } });
    expect(faultEvent(other)).toEqual({ event: "playground_fault", properties: { code: "PLAYGROUND" } });
    expect(JSON.stringify([faultEvent(library), faultEvent(other)])).not.toContain("secret");
  });

  test("each event carries only its listed properties", () => {
    expect(SITE_EVENTS.map((event) => [event.event, Object.keys(event.properties ?? {}).sort()])).toEqual([
      ["install_copy", ["outcome"]],
      ["code_copy", ["block", "outcome"]],
      ["playground_variant", ["variant"]],
      ["playground_layers", ["layers"]],
      ["playground_fault", ["code"]],
    ]);
  });

  test("the privacy page lists each event that a builder makes", () => {
    const html = page("/privacy/");
    expect(SITE_EVENTS.map((event) => event.event).filter((name) => !html.includes(`<code>${name}</code>`))).toEqual([]);
  });

  test("every site event reaches the built JS", () => {
    const files = (dir: string): string[] =>
      readdirSync(dir, { withFileTypes: true }).flatMap((entry) =>
        entry.isDirectory() ? files(join(dir, entry.name)) : entry.name.endsWith(".js") ? [join(dir, entry.name)] : [],
      );
    // The privacy page lists every name as text, and its chunk holds them whether or not a call site sends them: it
    // would hide a call site that was removed. Its chunk is the one with the page's own last heading.
    const code = files(join(BUILD, "_app/immutable"))
      .map((file) => readFileSync(file, "utf8"))
      .filter((text) => !text.includes("What the site does not do"))
      .join("\n");
    const missing = SITE_EVENTS.map((event) => event.event).filter((name) => !code.includes(`\`${name}\``) && !code.includes(`"${name}"`) && !code.includes(`'${name}'`));
    expect(missing).toEqual([]);
  });

  test("no capture runs on the playground's frame path", () => {
    const source = readFileSync(join(SITE, "src/lib/Playground.svelte"), "utf8");
    const start = source.indexOf("  function frame(");
    const end = source.indexOf("  onMount(", start);
    expect(start).toBeGreaterThan(0);
    expect(end).toBeGreaterThan(start);
    expect(source.slice(start, end)).not.toContain("analytics");
  });
});
