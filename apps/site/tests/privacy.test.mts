// The privacy page (site-analytics Phase 2): it names every event that the site sends. A reader can only agree to what
// the page lists, so an event that the dictionary holds and the page lacks is a defect.
import { describe, expect, test } from "bun:test";
import { page } from "./built.mts";

/// The dictionary of `.claude/tasks/site-analytics.md` (E1–E6, by event name). E7 (`$web_vitals`) is withheld: OQ7 is open.
const DICTIONARY = [
  "$pageview",
  "$pageleave",
  "install_copy",
  "code_copy",
  "playground_variant",
  "playground_layers",
  "playground_fault",
];

describe("privacy", () => {
  test("the page lists every event of the dictionary", () => {
    const html = page("/privacy/");
    const missing = DICTIONARY.filter((name) => !html.includes(`<code>${name}</code>`));
    expect(missing).toEqual([]);
  });

  test("the page names the three states of the visitor", () => {
    const text = page("/privacy/").replace(/<[^>]+>/g, " ");
    for (const state of ["have not chosen", "accept", "reject"]) expect(text).toContain(state);
  });
});
