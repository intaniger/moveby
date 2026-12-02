// The landing page's own data: its three steps and the two helpers of the size fact. Read by the page and by
// the tests, so this file imports types only.
import type { Language } from './highlight';

export interface Step {
  title: string;
  blurb: string;
  /// A file under `samples/`, and the lines of it that the step shows (1-based, both included). No lines: all of it.
  path: string;
  lines?: [number, number];
  /// The tab's name, when it is not the file's name.
  tab?: string;
  language?: Language;
  /// A token that the shown lines must hold. A file that changes under the step turns a test red.
  needle: string;
}

/// How it works, in four steps. Each one shows lines of a real file, and `tests/landing.test.mts` reads them.
export const STEPS: Step[] = [
  {
    title: 'Lay out the road',
    blurb: 'The route in metres and degrees: straights, turns and hills. Lanes and ground tiles go in the same file.',
    path: 'quick-start/road.json',
    lines: [4, 10],
    needle: '{ "length": 60, "turn": 45 }'
  },
  {
    title: 'Describe the scene',
    blurb: 'Objects and their motion, in moveby-lang.',
    path: 'quick-start/scene.moveby',
    lines: [12, 17],
    needle: 'object tree = image(moveby.asset.tree)'
  },
  {
    title: 'Build the track',
    blurb: 'One command reads the scene, the road and the atlas of images, and writes the track, the module and its types.',
    path: 'landing/build.txt',
    tab: 'terminal',
    language: 'sh',
    needle: 'npx moveby build scene.moveby road.json atlas.json'
  },
  {
    title: 'Draw it',
    blurb: 'Your page owns the input. Pass it on each frame.',
    path: 'quick-start/smallest-road/driving.ts',
    lines: [9, 16],
    needle: 'scene.draw({ position: progress * trackLength })'
  }
];

/// A size on the page, in kilobytes of 1000 bytes (the unit of bundlephobia).
export const kB = (bytes: number) => Math.round(bytes / 1000);

/// Bundlephobia's page for one version of the package: the size fact links here (landing-page Decision).
export const bundlephobia = (name: string, version: string) => `https://bundlephobia.com/package/${name}@${version}`;
