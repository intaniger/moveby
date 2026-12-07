# moveby

> {{description}}

These pages document `@i7r.tech/moveby` {{version}}.

moveby draws a road you drive through, in a browser canvas. You write a scene in the moveby-lang
language, build it with the `moveby` command, and draw it in a page with a small TypeScript API. The
package ships its own engine: no Rust toolchain, no bundler settings.

## Get started

- [Quick Start](https://moveby.i7r.tech/quick-start/): a road through a page, in minutes
- [moveby in a Vite app](https://moveby.i7r.tech/vite/): the sample app, step by step

## Try it

- [Playground](https://moveby.i7r.tech/playground/): edit a scene and watch it draw
- [Showcase](https://moveby.i7r.tech/showcase/): curves and motion, each card drawn by its own scene

## Learn

- [Scenes in moveby-lang](https://moveby.i7r.tech/language/): the objects, the values and the `when` blocks of a scene
- [Lighting a scene](https://moveby.i7r.tech/lighting/): lamps, beams, halos, and the ambient and sky colour

## Reference

- [The moveby command](https://moveby.i7r.tech/reference/cli/): `moveby build`, its inputs and its diagnostics
- [The JavaScript API](https://moveby.i7r.tech/reference/api/): every export of the package, with its signatures
- [The road file](https://moveby.i7r.tech/reference/road-file/): `road.json`, the route, the lanes and the fields
- [The atlas file and the font](https://moveby.i7r.tech/reference/atlas-file/): the sprite sheet and the glyph sheet
- [Error codes](https://moveby.i7r.tech/reference/errors/): every code the library raises, with its message

## More

- [Benchmark](https://moveby.i7r.tech/benchmark/): frame time on three GPUs
- [Planned](https://moveby.i7r.tech/planned/): what the library does not do yet
- [Privacy](https://moveby.i7r.tech/privacy/): what the site collects, and the choices you have

## For agents

- [The full text](https://moveby.i7r.tech/llms-full.txt): everything in one file — the engine's rules, the language, the shipped declarations and the error table
