// `track.d.ts` types a scene's inputs, and `tsc` holds a page to them (scene-wasm-handoff, decision
// 13). The generator is `trackTypes`. This builds a real `track.d.ts` from a fixture, writes a page's
// use of it beside the file, and runs `tsc` on both. An `@ts-expect-error` that flags nothing is an
// error to `tsc` ("Unused '@ts-expect-error' directive"), so a wrong type fails the test by itself;
// the second test shows that failure. Needs the gate build once
// (`bun run --cwd packages/wasm-engine build:stable`): the page's types reach the engine's `.d.ts`.
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { describe, expect, it } from 'bun:test'
import { readHostTable, trackTypes } from '@repo/engine-binding/scene-module'

const ROOT = new URL('../../../', import.meta.url)
const TSC = new URL('node_modules/.bin/tsc', ROOT)
const BINDING = new URL('packages/engine-binding/src/', ROOT)

if (!existsSync(new URL('packages/wasm-engine/dist/wasm_engine.d.ts', ROOT))) {
  throw new Error('dist/ is missing: run "bun run --cwd packages/wasm-engine build:stable"')
}

const FIXTURES = JSON.parse(
  readFileSync(new URL('./fixtures/scene-modules.json', import.meta.url), 'utf8'),
).fixtures

function hostOf(name: string): Uint8Array {
  return new Uint8Array(Buffer.from(FIXTURES[name].host, 'base64'))
}

/// The page: the scene's types from `./track.js`, used the right way and, on the marked lines, the
/// wrong way. A marker sits on its own line above the call it indicts (a trailing marker in `tsc`
/// suppresses the line after it). Each wrong line must be rejected, or `tsc` reports its marker as
/// unused.
function page(): string {
  return `
/// <reference path="${BINDING.pathname}glsl.d.ts" />
import type { Scene } from "${BINDING.pathname}scene";
import type { LoadInputs, Track } from "${BINDING.pathname}scene-module";
import type { SceneDynamic, SceneUsing } from "./track.js";

declare const scene: Scene<SceneDynamic>;
declare const plain: Scene;
declare const loadTrack: <Using extends object>(
  trackBytes: Uint8Array, sceneBytes: Uint8Array, inputs?: LoadInputs<Using>,
) => Promise<Track>;

scene.draw({ position: 1, camera: { x: 0 } });
// @ts-expect-error — camera.x is an input of this scene
scene.draw({ position: 1 });
// @ts-expect-error — speed is no input of it
scene.draw({ position: 1, camera: { x: 0 }, speed: 2 });
// @ts-expect-error — an input is a number
scene.draw({ position: 1, camera: { x: "0" } });

plain.draw();
// @ts-expect-error — an engine alone takes no dynamic inputs
plain.draw({ position: 1 });

loadTrack<SceneUsing>(new Uint8Array(0), new Uint8Array(0), { using: { lamp: { start: 3 } } });
// @ts-expect-error — lamp.start is missing
loadTrack<SceneUsing>(new Uint8Array(0), new Uint8Array(0), { using: {} });
// @ts-expect-error — so is start
loadTrack<SceneUsing>(new Uint8Array(0), new Uint8Array(0), { using: { lamp: {} } });
// @ts-expect-error — a number, not a word
loadTrack<SceneUsing>(new Uint8Array(0), new Uint8Array(0), { using: { lamp: { start: "3" } } });
`
}

/// Type-check a page against a `track.d.ts` of `trackTypes`: what `tsc` said, and how it ended.
function typeCheck(trackTypesText: string): { exit: number | null; output: string } {
  const dir = mkdtempSync(join(tmpdir(), 'moveby-track-types-'))
  try {
    writeFileSync(
      join(dir, 'tsconfig.json'),
      JSON.stringify({
        compilerOptions: {
          strict: true,
          noEmit: true,
          target: 'ES2022',
          module: 'ESNext',
          moduleResolution: 'bundler',
          lib: ['ES2022', 'DOM'],
          skipLibCheck: true,
          noUncheckedIndexedAccess: true,
        },
        files: ['page.ts'],
      }),
    )
    writeFileSync(join(dir, 'track.d.ts'), trackTypesText)
    writeFileSync(join(dir, 'page.ts'), page())
    const tsc = Bun.spawnSync([TSC.pathname, '-p', dir], { stdout: 'pipe', stderr: 'pipe' })
    return { exit: tsc.exitCode, output: tsc.stdout.toString() + tsc.stderr.toString() }
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
}

describe('track.d.ts', () => {
  it('types the inputs of the scene: tsc accepts a right draw and load, rejects each wrong one', () => {
    // Every marked line is rejected (no "unused directive"), and no other line is.
    expect(typeCheck(trackTypes(readHostTable(hostOf('nested-inputs'))))).toEqual({ exit: 0, output: '' })
  })

  it('and the check can fail: an anything-goes type leaves every marker that indicts it unused', () => {
    const anything = 'export type SceneDynamic = Record<string, any>\nexport type SceneUsing = Record<string, any>\n'
    const { exit, output } = typeCheck(anything)
    expect(exit).not.toBe(0)
    // Six of the seven markers indict the generated types. The seventh, an engine-alone scene's
    // `draw({ … })`, indicts a type this mutation does not touch: it stays rejected.
    expect(output.split("Unused '@ts-expect-error' directive").length - 1).toBe(6)
  })
})
