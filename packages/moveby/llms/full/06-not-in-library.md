## Not in the library

What moveby does not do, so an agent does not reach for it:

- **No shadows and no occlusion for light.** A light shines through a hill and through a sign. The
  terrain hides a halo; an image does not, so a lamp behind a tree still shows its halo.
<!-- packages/moveby/README.md "Light" (the bullets); packages/engine-binding/src/passes/glow.ts draws every halo that reaches the view -->
- **No `dispose`.** A scene holds its GL state until the page drops it (the declarations block above
  shows every export; there is no `dispose` among them).
<!-- packages/engine-binding/src/scene.ts — no dispose method exists; the declarations block in "The TypeScript framework" is the shipped proof -->
- **No `devicePixelRatio` handling.** The canvas takes its CSS size at each draw; crisp pixels on a
  scaled canvas are the page's own resize (see the framework section).
<!-- packages/engine-binding/src/scene.ts `draw` -->
- **No markdown pages on the site.** The site's pages are HTML with live canvases. This file and
  the index are the text an agent reads; the index links to the HTML pages for the parts that need a
  picture.
- **No animation inside the engine.** The engine draws states; the scene module computes them. There
  is no tween channel and no clock in the engine's vertex path.
<!-- lib-retire-animation deleted the engine's animation (the board's row); the scene module owns `delta` -->
- **No `!=`, no `&&`, no chained comparison (`1 < x < 5`), and no exponent form (`1e5`) in the
  language.** The comparisons are `< > <= >= ==`, and numbers are decimal.
<!-- apps/site/src/routes/language/+page.svelte, the "rules that can surprise you" table -->
- **The pinned compiler's own guide teaches a wider dialect.** `moveby-lang` ships a guide whose
  examples use property names and object kinds that `moveby build` refuses. The language section
  above is what this package accepts; treat the guide's examples as inspiration, not as spec.
<!-- docs-integrator-gaps (the board): the library's `checkScene` refuses the guide's `cell(N) { … }` dialect with `SCENE_KIND` while the compiler itself accepts it -->
- **No studio, no editor, no viewer binary.** The package ships the library and the `moveby build`
  command, nothing else.
<!-- packages/moveby/package.json `files` and `bin` -->
