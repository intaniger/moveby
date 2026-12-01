// The type test of lib-package Phase 2: the RFC's gate. It packs the tarball into its own folder,
// installs it with npm, copies this folder's page and tsconfig beside the install, and runs tsc over
// them. The page imports every export; a declaration the build dropped or a specifier it rewrote
// wrongly is a red exit.
import { cpSync, existsSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "bun:test";

const PACKAGE = join(import.meta.dir, "..");
const TYPES = join(PACKAGE, "tests/types");
const REPO = join(PACKAGE, "../..");

test("the tarball's types check a page that imports every export", () => {
  if (!existsSync(join(PACKAGE, "dist/index.d.ts"))) {
    throw new Error('dist/ is missing: run "bun run --cwd packages/moveby build" first');
  }
  const folder = mkdtempSync(join(tmpdir(), "moveby-types-"));
  try {
    writeFileSync(
      join(folder, "package.json"),
      JSON.stringify({ name: "type-test", private: true, type: "module" }),
    );
    const pack = Bun.spawnSync(["npm", "pack", "--json", "--pack-destination", folder], { cwd: PACKAGE });
    if (pack.exitCode !== 0) {
      throw new Error(`npm pack failed:\n${pack.stdout.toString()}${pack.stderr.toString()}`);
    }
    const [entry] = JSON.parse(pack.stdout.toString()) as { filename: string }[];
    if (!entry) throw new Error("npm pack printed no entry");
    const install = Bun.spawnSync(["npm", "install", "--no-save", join(folder, entry.filename)], {
      cwd: folder,
    });
    if (install.exitCode !== 0) {
      throw new Error(`npm install of the tarball failed:\n${install.stdout.toString()}${install.stderr.toString()}`);
    }
    cpSync(join(TYPES, "page.ts"), join(folder, "page.ts"));
    cpSync(join(TYPES, "tsconfig.json"), join(folder, "tsconfig.json"));
    const tsc = Bun.spawnSync(
      [process.execPath, join(REPO, "node_modules/.bin/tsc"), "--noEmit", "-p", join(folder, "tsconfig.json")],
      { stdout: "pipe", stderr: "pipe" },
    );
    if (tsc.exitCode !== 0) {
      throw new Error(`tsc over the installed tarball's types failed:\n${tsc.stdout.toString()}${tsc.stderr.toString()}`);
    }
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}, 120000);
