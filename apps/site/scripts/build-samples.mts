// The first step of the site's build: `moveby build` on every sample folder, then the playground's
// variants copied to `static/tracks/`. A sample that does not build stops the site's build.
//
//   bun run scripts/build-samples.mts
import { relative } from "node:path";
import { SAMPLES, SITE, buildSample, findNode, publishVariant, sampleFolders, variantFolders } from "./samples.mts";

const node = findNode();
for (const folder of sampleFolders()) {
  const result = buildSample(folder, node);
  if (result.exitCode !== 0) {
    throw new Error(`moveby build failed in ${relative(SITE, folder)}:\n${result.output}`);
  }
  console.log(`built ${relative(SAMPLES, folder)}`);
}
for (const folder of variantFolders()) console.log(`published ${publishVariant(folder)}`);
