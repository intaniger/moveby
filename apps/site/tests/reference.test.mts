// The reference pages read their facts from one home each (docs-site Phase 2): the error table from the
// installed package's ERROR_MESSAGES, the keys from the workspace's JSON schemas. These tests derive the
// expected rows from those homes with code of their own, and read the built pages.
import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { ERROR_MESSAGES } from "@i7r.tech/moveby";
import { SITE } from "../scripts/samples.mts";
import { page, unescapeHtml } from "./built.mts";

describe("reference", () => {
  test("every error code has one row", () => {
    const html = page("/reference/errors/");
    const rows = [...html.matchAll(/<tr id="([A-Z0-9_]+)" data-code="\1"><td><code>\1<\/code><\/td><td>(.*?)<\/td><\/tr>/g)];
    const expected = Object.entries(ERROR_MESSAGES);
    expect(expected.length).toBeGreaterThan(50);
    // One row for each code, nothing else, and the message of that code in the row.
    expect(rows.map((row) => row[1]).sort()).toEqual(expected.map(([code]) => code).sort());
    for (const [code, message] of expected) {
      expect(unescapeHtml(rows.find((row) => row[1] === code)![2]!)).toBe(message);
    }
    // No row outside the table: the page mentions the count of the package it was built from.
    expect(html).toContain(`This version has ${expected.length} codes.`);
  });

  /// The (owner, key) pair of every key of every `properties` map in a schema. The owner is the JSON
  /// pointer of the node that holds the map: a separate walk from the site's own. An `anyOf` branch
  /// restates keys of its owner to say "at least one of them is required": it adds no key, and the walk
  /// checks that instead of counting it.
  function keysOf(node: unknown, pointer: string, found: string[], restated: string[] = []): string[] {
    if (typeof node !== "object" || node === null) return found;
    for (const [name, value] of Object.entries(node)) {
      const inBranch = /\/anyOf\/\d+$/.test(pointer);
      if (name === "properties" && typeof value === "object" && value !== null && !Array.isArray(value)) {
        for (const key of Object.keys(value)) (inBranch ? restated : found).push(`${pointer}|${key}`);
      }
      keysOf(value, `${pointer}/${name}`, found, restated);
    }
    return found;
  }

  /// The keys that `anyOf` branches restate, each with the pointer of its owner.
  function restatedKeys(schema: unknown): string[] {
    const found: string[] = [];
    const walk = (node: unknown, pointer: string) => {
      if (typeof node !== "object" || node === null) return;
      for (const [name, value] of Object.entries(node)) {
        if (name === "anyOf" && Array.isArray(value)) {
          for (const branch of value) {
            for (const key of Object.keys(branch?.properties ?? {})) found.push(`${pointer}|${key}`);
          }
        }
        walk(value, `${pointer}/${name}`);
      }
    };
    walk(schema, "road#");
    return found;
  }

  const SCHEMAS = join(SITE, "../../packages/moveby-build");
  const schema = (name: string) => JSON.parse(readFileSync(join(SCHEMAS, `${name}.schema.json`), "utf8"));
  /// The rows of a page: the (table, key) pair of each `<tr data-table data-key>`.
  const rowsOf = (html: string) =>
    [...html.matchAll(/<tr data-table="([^"]*)" data-key="([^"]*)">/g)].map((row) => `${row[1]}|${row[2]}`);

  test("every schema key has one row", () => {
    const road = rowsOf(page("/reference/road-file/"));
    const expectedRoad = keysOf(schema("road"), "road#", []);
    expect(expectedRoad.length).toBeGreaterThan(20);
    expect(road.sort()).toEqual(expectedRoad.sort());
    // Every key that a branch restates is a key of its owner, so no key hides in a branch.
    const restated = restatedKeys(schema("road"));
    expect(restated.length).toBeGreaterThan(0);
    for (const entry of restated) expect(expectedRoad).toContain(entry);

    const atlasPage = rowsOf(page("/reference/atlas-file/"));
    const expectedAtlas = [...keysOf(schema("atlas"), "atlas#", []), ...keysOf(schema("font"), "font#", [])];
    expect(atlasPage.sort()).toEqual(expectedAtlas.sort());
  });

  test("a road key that the schema describes shows its description", () => {
    const html = page("/reference/road-file/");
    const lanes = schema("road").$defs.laneEntry.properties.divider;
    expect(lanes.enum).toEqual(["dashed", "solid", "double"]);
    expect(html).toContain("&quot;dashed&quot; | &quot;solid&quot; | &quot;double&quot;".replace(/&quot;/g, '"'));
  });
});
