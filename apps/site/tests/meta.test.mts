// The share tags of every built page (`src/lib/meta.ts`): a search result and a link preview show the page's own
// title, description and card. A page with no entry, a tag the layout lost, or a card that is missing or the wrong
// size makes this file red.
import { describe, expect, test } from "bun:test";
import { existsSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { SITE } from "../scripts/samples.mts";
import { CARD, META, ORIGIN, SITE_NAME, documentTitle } from "../src/lib/meta.ts";
import { BUILD, page, routes, unescapeHtml } from "./built.mts";

/// The content of the one `<meta>` tag with this `property` or `name`; a missing or repeated tag throws.
function tag(html: string, key: string): string {
  const found = [...html.matchAll(new RegExp(`<meta (?:property|name)="${key}" content="([^"]*)"`, "g"))];
  if (found.length !== 1) throw new Error(`${found.length} <meta> tags for ${key}`);
  return unescapeHtml(found[0]![1]!);
}

/// The width and height of a baseline or progressive JPEG, from its start-of-frame segment.
function jpegSize(bytes: Uint8Array): { width: number; height: number } {
  if (bytes[0] !== 0xff || bytes[1] !== 0xd8) throw new Error("not a JPEG");
  for (let at = 2; at + 9 < bytes.length; ) {
    if (bytes[at] !== 0xff) throw new Error(`no marker at byte ${at}`);
    const marker = bytes[at + 1]!;
    const length = (bytes[at + 2]! << 8) | bytes[at + 3]!;
    if (marker >= 0xc0 && marker <= 0xc2) {
      return { height: (bytes[at + 5]! << 8) | bytes[at + 6]!, width: (bytes[at + 7]! << 8) | bytes[at + 8]! };
    }
    at += 2 + length;
  }
  throw new Error("no start-of-frame segment");
}

describe("meta", () => {
  test("every built page has an entry, and every entry is a built page", () => {
    expect(routes().filter((route) => !META[route])).toEqual([]);
    expect(Object.keys(META).filter((route) => !routes().includes(route))).toEqual([]);
  });

  test("each page carries its title, its description and its card, with absolute URLs", () => {
    for (const route of routes()) {
      const meta = META[route]!;
      const html = page(route);
      const titles = [...html.matchAll(/<title>([^<]*)<\/title>/g)].map((match) => unescapeHtml(match[1]!));
      // One title: a page that keeps its own <svelte:head><title> next to the layout's shows two.
      expect({ route, titles }).toEqual({ route, titles: [documentTitle(route, meta)] });
      const url = ORIGIN + route;
      const image = `${ORIGIN}/og/${meta.card.file}`;
      const expected = {
        description: meta.description,
        "og:type": "website",
        "og:site_name": SITE_NAME,
        "og:locale": "en_US",
        "og:url": url,
        "og:title": meta.title,
        "og:description": meta.description,
        "og:image": image,
        "og:image:type": "image/jpeg",
        "og:image:width": String(CARD.width),
        "og:image:height": String(CARD.height),
        "og:image:alt": meta.card.alt,
        "twitter:card": "summary_large_image",
        "twitter:title": meta.title,
        "twitter:description": meta.description,
        "twitter:image": image,
        "twitter:image:alt": meta.card.alt,
      };
      const shown = Object.fromEntries(Object.keys(expected).map((key) => [key, tag(html, key)]));
      expect({ route, ...shown }).toEqual({ route, ...expected });
      expect(html).toContain(`<link rel="canonical" href="${url}"/>`);
    }
  });

  test("a title and a description fit a search result, and no two pages share one", () => {
    const entries = Object.entries(META);
    // Longer text is cut with an ellipsis in a search result and in most previews.
    const long = entries.flatMap(([route, meta]) => [
      ...(meta.title.length > 60 ? [`${route}: the title has ${meta.title.length} characters`] : []),
      ...(meta.description.length > 160 ? [`${route}: the description has ${meta.description.length} characters`] : []),
      ...(meta.description.length < 70 ? [`${route}: the description has only ${meta.description.length} characters`] : []),
    ]);
    expect(long).toEqual([]);
    for (const field of ["title", "description"] as const) {
      expect(new Set(entries.map(([, meta]) => meta[field])).size).toBe(entries.length);
    }
    expect(new Set(entries.map(([, meta]) => meta.card.file)).size).toBe(entries.length);
  });

  test("each card is a committed 1200 × 630 JPEG, served by the built site", () => {
    for (const [route, meta] of Object.entries(META)) {
      const source = join(SITE, "static/og", meta.card.file);
      expect({ route, committed: existsSync(source) }).toEqual({ route, committed: true });
      const built = join(BUILD, "og", meta.card.file);
      // The built copy is the committed file: `og.mts` changed a card, and the site was not built again.
      expect({ route, built: readFileSync(built).equals(readFileSync(source)) }).toEqual({ route, built: true });
      expect({ route, ...jpegSize(readFileSync(source)) }).toEqual({ route, width: CARD.width, height: CARD.height });
      // A preview fetches the card on every share: keep it small.
      expect({ route, small: statSync(source).size < 200_000 }).toEqual({ route, small: true });
    }
  });
});
