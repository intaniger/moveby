import { errorRows } from '$lib/server/errors';

export function load() {
  return { rows: errorRows() };
}
