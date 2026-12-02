// Every code sample on the site is a file under `samples/`. A page names the file; this module hands
// back its text. No sample text is pasted into a page. A name that no file has is an error of the
// build, never an empty block.
import type { Language } from './highlight';

const FILES = import.meta.glob('/samples/**/*.{ts,json,moveby,txt}', {
  query: '?raw',
  import: 'default',
  eager: true
}) as Record<string, string>;

export function sampleText(path: string): string {
  const text = FILES[`/samples/${path}`];
  if (text === undefined) {
    throw new Error(
      `No sample file samples/${path}. A track.d.ts is written by "moveby build": run "bun run --cwd apps/site build-samples" first.`
    );
  }
  return text.replace(/\n$/, '');
}

export function languageOf(path: string): Language {
  if (path.endsWith('.moveby')) return 'moveby';
  if (path.endsWith('.json')) return 'json';
  return 'ts';
}
