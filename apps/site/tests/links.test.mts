// No internal link of the built site is dead: every `href` to a route finds its page, and every `#fragment`
// finds an id on its target page.
import { describe, expect, test } from "bun:test";
import { existsSync, statSync } from "node:fs";
import { join } from "node:path";
import { BUILD, page, routes } from "./built.mts";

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
        const href = match[1]!;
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
      for (const match of page(route).matchAll(/\bhref="(https?:[^"]*)"/g)) external.push(`${route}: ${match[1]}`);
    }
    expect(external).toEqual([]);
  });
});
