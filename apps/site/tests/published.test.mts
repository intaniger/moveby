// The site uses the published package at one exact version (decision 107, 112): an npm copy in its own
// `node_modules`, never a link to the workspace's `packages/moveby`.
import { describe, expect, test } from "bun:test";
import { lstatSync, readFileSync, realpathSync } from "node:fs";
import { join } from "node:path";
import { SITE } from "../scripts/samples.mts";

const REPO = join(SITE, "../..");
const read = (path: string) => readFileSync(path, "utf8");

describe("published", () => {
  const pinned = JSON.parse(read(join(SITE, "package.json"))).dependencies["@i7r.tech/moveby"] as string;
  const installed = join(SITE, "node_modules/@i7r.tech/moveby");

  test("the dependency is one exact version", () => {
    expect(pinned).toMatch(/^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/);
  });

  test("the installed package is an npm copy, not a link to the workspace", () => {
    expect(lstatSync(installed).isSymbolicLink()).toBe(false);
    expect(realpathSync(installed).startsWith(join(realpathSync(SITE), "node_modules"))).toBe(true);
    expect(realpathSync(installed).includes("/packages/")).toBe(false);
    expect(JSON.parse(read(join(installed, "package.json"))).version).toBe(pinned);
  });

  test("the site's own lockfile holds the registry's integrity hash for it", () => {
    const entry = read(join(SITE, "bun.lock"))
      .split("\n")
      .find((line) => line.trimStart().startsWith('"@i7r.tech/moveby": ['));
    expect(entry).toContain(`"@i7r.tech/moveby@${pinned}"`);
    expect(entry).toMatch(/"sha512-[A-Za-z0-9+/=]+"\],?$/);
  });

  test("posthog-js is one exact version", () => {
    const version = JSON.parse(read(join(SITE, "package.json"))).dependencies["posthog-js"] as string;
    expect(version).toMatch(/^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/);
    expect(JSON.parse(read(join(SITE, "node_modules/posthog-js/package.json"))).version).toBe(version);
  });

  test("the site is outside the root workspace", () => {
    expect(JSON.parse(read(join(REPO, "package.json"))).workspaces).toEqual(["packages/*"]);
  });
});
