// The engine for this page, linked by hand. The engine is built for bundlers: its entry imports the
// module's exports by name, and the module imports its own glue back. A plain browser can do neither.
// This does what a bundler does: fetch the module, instantiate it with its glue as its imports, hand
// the glue the exports, and run the module's start. The classes are then re-exported under the name
// the binding asks for: the page's import map sends `@repo/wasm-engine` here. (How the engine ships
// for browsers is `lib-package`'s decision; this serves the measurement only.)
import * as glue from "../../../wasm-engine/dist/wasm_engine_bg.js";

const bytes = await (await fetch(new URL("./engine.wasm", import.meta.url))).arrayBuffer();
const module = await WebAssembly.compile(bytes);
// Every module the engine imports is its glue file.
const imports: Record<string, Record<string, unknown>> = {};
for (const { module: name } of WebAssembly.Module.imports(module)) imports[name] = glue;
const { exports } = await WebAssembly.instantiate(module, imports);
glue.__wbg_set_wasm(exports);
(exports as { __wbindgen_start: () => void }).__wbindgen_start();

export const Engine = glue.Engine;
export const Rows = glue.Rows;
export const encode_config_bytes = glue.encode_config_bytes;
