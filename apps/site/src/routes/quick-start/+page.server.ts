import { statSync } from 'node:fs';
import { join } from 'node:path';

// The engine's size is a fact of the installed package. The page reads it from the file at build time
// and does not copy a number into its text.
export function load() {
  const wasm = join(process.cwd(), 'node_modules/@i7r.tech/moveby/dist/engine/wasm_engine_bg.wasm');
  return { engineBytes: statSync(wasm).size };
}
