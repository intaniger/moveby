// The engine for the viewer page, linked by hand from bytes that the page holds. It is the twin of
// `engine-web.ts`, which fetches the module from the measurement's server: a page opened as a file
// cannot fetch a file beside it. `view.ts` sends `@repo/wasm-engine` here.
import * as glue from "../../../wasm-engine/dist/wasm_engine_bg.js";
import { engineWasm } from "embed:files";
import { unzip } from "./view-unzip";

const module = await WebAssembly.compile(await unzip(engineWasm));
// Every module the engine imports is its glue file.
const imports: Record<string, Record<string, unknown>> = {};
for (const { module: name } of WebAssembly.Module.imports(module)) imports[name] = glue;
const { exports } = await WebAssembly.instantiate(module, imports as WebAssembly.Imports);
glue.__wbg_set_wasm(exports);
(exports as { __wbindgen_start: () => void }).__wbindgen_start();

export const Engine = glue.Engine;
export const Rows = glue.Rows;
export const encode_config_bytes = glue.encode_config_bytes;
