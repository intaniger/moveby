// The built site, for the tests that read it. They need `bun run --cwd apps/site build` once.
import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { join, relative } from "node:path";
import { SITE } from "../scripts/samples.mts";

export const BUILD = join(SITE, "build");

if (!existsSync(join(BUILD, "index.html"))) {
  throw new Error('apps/site/build/ is missing: run "bun run --cwd apps/site build" first');
}

/// The HTML of the page at a route such as "/reference/errors/".
export function page(route: string): string {
  return readFileSync(join(BUILD, route, "index.html"), "utf8");
}

/// Every built HTML page, as its route.
export function routes(dir = BUILD): string[] {
  const found: string[] = [];
  for (const name of readdirSync(dir).sort()) {
    const path = join(dir, name);
    if (name === "_app") continue;
    if (statSync(path).isDirectory()) found.push(...routes(path));
    else if (name === "index.html") found.push("/" + relative(BUILD, dir) + (dir === BUILD ? "" : "/"));
  }
  return found;
}

/// The text of an HTML attribute value, as the browser reads it.
export const unescapeHtml = (text: string) =>
  text.replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&quot;/g, '"').replace(/&#39;/g, "'").replace(/&amp;/g, "&");
