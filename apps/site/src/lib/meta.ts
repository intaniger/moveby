// What a page says about itself to a search engine and to a link preview (Open Graph, X/Twitter cards): its title,
// its description, and its share card. This file is the one home of that text. `+layout.svelte` writes the head
// tags from it, `scripts/og.mts` draws each card from it, and `tests/meta.test.mts` checks the built pages against it.
//
// The text is for people who did not ask to read it: a link in a chat, a search result. Keep it short and concrete,
// and claim only what the page itself shows.
import size from './generated/size.json';
import { kB } from './landing';

/// The address the site is served from (the Vercel project `moveby`). A preview needs absolute URLs.
export const ORIGIN = 'https://moveby.i7r.tech';
export const SITE_NAME = 'moveby';
/// The size of every card, in pixels. 1200 × 630 is the size that Open Graph and X show without a crop.
export const CARD = { width: 1200, height: 630 } as const;

/// A card's picture. A frame is one frame of a track, drawn by the library: `scripts/og.mts` picks `variant` on the
/// playground and drives the position to `at` in steps of 1 m, so a block that starts on `delta position` shows as it
/// does for a reader. A cover is an image under `static/`, shown from its left edge at the right of the card.
export interface Frame {
  variant: string;
  at: number;
}
export interface Cover {
  cover: string;
}

export interface PageMeta {
  /// The page's own name, for `<title>` and `og:title`.
  title: string;
  /// One or two sentences, at most 160 characters: the snippet under a search result and in a preview.
  description: string;
  /// The share card: a file under `static/og/`, and what it shows.
  card: {
    file: string;
    /// The small line over the headline.
    eyebrow: string;
    /// Put the small line under the headline, not over it.
    eyebrowBelow?: boolean;
    headline: string;
    picture: Frame | Cover;
    /// The card, in words, for a reader who cannot see it (`og:image:alt`).
    alt: string;
  };
}

const quickStart = (at: number): Frame => ({ variant: 'quick-start', at });
const play = (variant: string, at: number): Frame => ({ variant, at });

/// Every page of the site, by its route. A built page with no entry here fails `tests/meta.test.mts`.
export const META: Record<string, PageMeta> = {
  '/': {
    title: 'moveby: 3D animation system in Rust, WebAssembly and WebGL',
    description: `Write a scene in a small language, build it once, and draw it along a 3D road on any web page. Raw WebGL, ${kB(size.total)} kB gzipped, under 1.5 ms per frame.`,
    card: {
      file: 'home.jpg',
      eyebrow: 'npm install @i7r.tech/moveby',
      eyebrowBelow: true,
      headline: '3D animation system in Rust, WebAssembly and WebGL.',
      picture: { cover: 'moveby-lang.jpeg' },
      alt: 'The moveby share card: "3D animation system in Rust, WebAssembly and WebGL", beside the first lines of a scene written in moveby-lang, in a code editor.'
    }
  },
  '/quick-start/': {
    title: 'Quick Start: draw your first 3D road',
    description:
      'Install one package, write a short scene, build it, and draw a road with a tree and a sign on your page. Then let the page scroll drive the ride.',
    card: {
      file: 'quick-start.jpg',
      eyebrow: 'Quick Start',
      headline: 'Draw your first 3D road.',
      picture: quickStart(31),
      alt: 'The Quick Start share card: "Draw your first 3D road", beside a road with a sign that reads HELLO.'
    }
  },
  '/vite/': {
    title: 'moveby in a Vite app: serve the track',
    description:
      'Where the scene and the three build outputs go in a Vite app with plain TypeScript, how to get their URLs, and how --watch works with the dev server.',
    card: {
      file: 'vite.jpg',
      eyebrow: 'moveby in a Vite app',
      headline: 'Put the road in your app.',
      picture: quickStart(180),
      alt: 'The Vite app share card: "Put the road in your app.", beside a road with white lanes through grass.'
    }
  },
  '/playground/': {
    title: 'Playground: drive a 3D scene in your browser',
    description:
      'Pick a track, drag the position, and switch its layers on and off. The published package draws each frame live, just as your own page draws it.',
    card: {
      file: 'playground.jpg',
      eyebrow: 'Playground',
      headline: 'Drive a 3D scene in your browser.',
      picture: play('switchbacks', 424),
      alt: 'The playground share card: "Drive a 3D scene in your browser", beside a mountain road with yellow centre lines.'
    }
  },
  '/showcase/': {
    title: 'Showcase: motion that follows the slider',
    description:
      'Drag the slider back, and the parcel un-bounces. See why, then five curves from a production ride: a spiral, a double jump, a hand on a spring.',
    card: {
      file: 'showcase.jpg',
      eyebrow: 'Showcase',
      headline: 'Scrub it. The scene follows.',
      picture: play('launch-night', 130),
      alt: 'The showcase share card: "Scrub it. The scene follows.", beside the Launch Night road with the parcel and its shadow ahead.'
    }
  },
  '/language/': {
    title: 'moveby-lang: write a scene as plain math',
    description:
      'A scene is a small program over numbers, with no clock and no loop. See its life cycle, inputs, camera, objects, WHEN and files.',
    card: {
      file: 'language.jpg',
      eyebrow: 'moveby-lang',
      headline: 'A scene is plain math.',
      picture: play('tiger_teaching', 45),
      alt: 'The language share card: "A scene is plain math.", beside a road with a ball in a bounce.'
    }
  },
  '/lighting/': {
    title: 'Lighting: lamps, beams and halos on a 3D road',
    description:
      'Add dusk, street lamps, a searchlight and halos to a scene, one step at a time, and watch each one change a live 3D road.',
    card: {
      file: 'lighting.jpg',
      eyebrow: 'Lighting',
      headline: 'Light a road, one lamp at a time.',
      picture: play('night-ride', 125),
      alt: 'The lighting share card: "Light a road, one lamp at a time.", beside a night road with a street lamp, its halo and a lit sign.'
    }
  },
  '/reference/cli/': {
    title: 'moveby build: from scene to track in one command',
    description:
      'One command turns a scene, a road and an atlas into a track. It runs on Node 22 or later with the compiler inside, and --watch builds again on save.',
    card: {
      file: 'cli.jpg',
      eyebrow: 'Reference · the moveby command',
      headline: 'One command, from scene to track.',
      picture: play('switchbacks', 193),
      alt: 'The moveby command share card: "One command, from scene to track.", beside a road with yellow centre lines.'
    }
  },
  '/reference/road-file/': {
    title: 'road.json: shape the ground of the ride',
    description:
      'Every key of the road file, with its type, its default and its meaning: the route, its lanes and the fields beside it. Read from the schema itself.',
    card: {
      file: 'road-file.jpg',
      eyebrow: 'Reference · road.json',
      headline: 'Shape the ground of the ride.',
      picture: quickStart(275),
      alt: 'The road file share card: "Shape the ground of the ride.", beside a road with white lanes between grass and sand.'
    }
  },
  '/reference/atlas-file/': {
    title: 'atlas.json and the font: cut your images',
    description:
      'Tell moveby how to cut your sprite sheet, your field tiles and the font of your signs. Every key of the atlas and font files, read from the schema.',
    card: {
      file: 'atlas-file.jpg',
      eyebrow: 'Reference · atlas.json',
      headline: 'Cut your images, set your font.',
      picture: play('chaos', 15),
      alt: 'The atlas file share card: "Cut your images, set your font.", beside a road with boxes and a yellow sign that reads CHAOS.'
    }
  },
  '/reference/api/': {
    title: 'JavaScript API: every export of moveby',
    description:
      'The exports of the package with their signatures, read from its type declarations, and how a scene treats the size and the context of its canvas.',
    card: {
      file: 'api.jpg',
      eyebrow: 'Reference · JavaScript API',
      headline: 'Load a track, draw a scene.',
      picture: play('switchbacks', 120),
      alt: 'The JavaScript API share card: "Load a track, draw a scene.", beside a mountain road with yellow centre lines.'
    }
  },
  '/reference/errors/': {
    title: 'Error codes: every fault has a stable code',
    description:
      'Each run-time fault is a MovebyError with a stable code and a plain message. The full list here is read from the package itself.',
    card: {
      file: 'errors.jpg',
      eyebrow: 'Reference · error codes',
      headline: 'Every fault has a stable code.',
      picture: play('log_1', 225),
      alt: 'The error codes share card: "Every fault has a stable code.", beside a road with a log that falls toward it.'
    }
  },
  '/benchmark/': {
    title: 'Benchmark: what a frame of moveby costs',
    description:
      'How much of each frame does moveby take? We timed every frame of six playground scenes in Chrome, with the package as npm ships it.',
    card: {
      file: 'benchmark.jpg',
      eyebrow: 'Benchmark',
      headline: 'Most of every frame stays yours.',
      picture: quickStart(214),
      alt: 'The benchmark share card: "Most of every frame stays yours.", beside a road with white lanes into the distance.'
    }
  },
  '/privacy/': {
    title: 'Privacy: what this site collects',
    description:
      'What moveby.i7r.tech counts, what it never collects, and what Accept and Reject change. Every event that the site sends is listed.',
    card: {
      file: 'privacy.jpg',
      eyebrow: 'Privacy',
      headline: 'What this site collects.',
      picture: quickStart(120),
      alt: 'The privacy share card: "What this site collects.", beside a grey road with a yellow centre line through grass.'
    }
  },
  '/planned/': {
    title: 'Planned: what moveby does next',
    description:
      'What moveby does not do yet: objects that follow a curved road, a build in the browser, a playground you can type in, and more.',
    card: {
      file: 'planned.jpg',
      eyebrow: 'Planned',
      headline: 'What moveby does next.',
      picture: quickStart(458),
      alt: 'The planned share card: "What moveby does next.", beside a straight road into the distance.'
    }
  }
};

/// The `<title>` of a page: the home page's title is whole; another page adds the site's name.
export const documentTitle = (route: string, meta: PageMeta) => (route === '/' ? meta.title : `${meta.title} · ${SITE_NAME}`);
