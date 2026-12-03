import { SENTENCES } from '$lib/api';
import { apiEntries } from '$lib/server/api';

export function load() {
  const order = Object.keys(SENTENCES);
  // An export with no sentence goes last, and its entry shows none: `tests/api.test.mts` names it.
  const rank = (name: string) => (order.includes(name) ? order.indexOf(name) : order.length);
  const entries = apiEntries()
    .sort((a, b) => rank(a.name) - rank(b.name))
    .map((entry) => ({ ...entry, sentence: SENTENCES[entry.name] ?? '' }));
  return { entries };
}
