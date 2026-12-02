import adapter from '@sveltejs/adapter-static';
import { vitePreprocess } from '@sveltejs/vite-plugin-svelte';

/** @type {import('@sveltejs/kit').Config} */
export default {
  preprocess: vitePreprocess(),
  kit: {
    // The built site is static and runs no server code (the plan's Requirements). `strict: true` makes a
    // route that cannot prerender a build error, not a silent gap.
    adapter: adapter({ pages: 'build', assets: 'build', strict: true }),
    // A broken internal link is an error of the build, as in apps/resume.
    prerender: {
      handleHttpError: ({ message }) => {
        throw new Error(message);
      }
    }
  }
};
