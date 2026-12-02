// No internal link of the built site is dead: every `href` to a route finds its page, and every `#fragment`
// finds an id on its target page.
import { describe, expect, test } from "bun:test";
import { existsSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { SITE } from "../scripts/samples.mts";
import { bundlephobia } from "../src/lib/landing.ts";
import { ORIGIN } from "../src/lib/meta.ts";
import { BUILD, page, routes } from "./built.mts";

/// The links out of the site that a decision allows. Today: the home page's size fact links to bundlephobia, at
/// the version that the site installs (landing-page, Tiger 2026-12-02). A new entry needs a decision of its own.
const installed = JSON.parse(readFileSync(join(SITE, "node_modules/@i7r.tech/moveby/package.json"), "utf8")) as {
  name: string;
  version: string;
};
const ALLOWED_EXTERNAL = [bundlephobia(installed.name, installed.version)];

/// Does a built file or page answer this path? A route is a folder with an index.html.
function answers(path: string): boolean {
  const file = join(BUILD, path);
  if (existsSync(file) && statSync(file).isFile()) return true;
  return existsSync(join(file, "index.html"));
}

describe("links", () => {
  test("no dead internal link", () => {
    const all = routes();
    expect(all.length).toBeGreaterThanOrEqual(8);
    const dead: string[] = [];
    for (const route of all) {
      const html = page(route);
      for (const match of html.matchAll(/\bhref="([^"]*)"/g)) {
        // The site's own address (the canonical link of each page) is a link inside the site: its page must answer.
        const href = match[1]!.startsWith(`${ORIGIN}/`) ? match[1]!.slice(ORIGIN.length) : match[1]!;
        if (/^(https?:|mailto:)/.test(href)) continue;
        // A relative href reads against the page's own address, as the browser reads it.
        const resolved = new URL(href, `http://site${route}`);
        const fragment = resolved.hash.slice(1);
        const target = decodeURIComponent(resolved.pathname);
        if (!answers(target)) {
          dead.push(`${route}: ${href} has no page`);
          continue;
        }
        if (fragment && existsSync(join(BUILD, target, "index.html"))) {
          const ids = page(target);
          if (!ids.includes(`id="${fragment}"`)) dead.push(`${route}: ${href} has no id "${fragment}"`);
        }
      }
    }
    expect(dead).toEqual([]);
  });

  test("the site names no external page", () => {
    // A link out of the site is a link no test here can follow: none is allowed without a decision.
    const external: string[] = [];
    for (const route of routes()) {
      for (const match of page(route).matchAll(/\bhref="(https?:[^"]*)"/g)) {
        if (!ALLOWED_EXTERNAL.includes(match[1]!) && !match[1]!.startsWith(`${ORIGIN}/`)) external.push(`${route}: ${match[1]}`);
      }
    }
    expect(external).toEqual([]);
  });
});
