// A bun preload plugin, loaded by bunfig.toml before the tests. It lets a test load the REAL engine:
// `import { Engine } from "@repo/wasm-engine"`.
//
// Why it is needed. The engine is built by wasm-pack for bundlers (`--target bundler`). Its entry does
// `import * as wasm from "./wasm_engine_bg.wasm"` and calls the module's exports by name
// (`wasm.__wbindgen_start()`), and the module imports its own glue back (`./wasm_engine_bg.js`). A
// page's bundler links both. bun's runtime does not: it gives a `.wasm` import one default export,
// and reports "no matching export" for a named one. So this instantiates the engine's module once —
// with the glue file beside it as its imports — and hands its exports out by name. It touches the
// engine's module only.
//
// The exports are wrapped at their own arity, so a call through them builds no argument list: the
// allocation tests count what the engine does, not what this bridge does.
Bun.plugin({
  name: "engine-wasm-exports",
  setup(build) {
    build.onLoad({ filter: /wasm_engine_bg\.wasm$/ }, async ({ path }) => {
      const module = await WebAssembly.compile(await Bun.file(path).arrayBuffer());
      const imports: Record<string, Record<string, unknown>> = {};
      for (const { module: name } of WebAssembly.Module.imports(module)) {
        imports[name] = await import(path.replace(/\.wasm$/, ".js"));
      }
      const { exports } = await WebAssembly.instantiate(module, imports);
      const holder = `__engine_wasm_exports`;
      Object.assign(globalThis, { [holder]: exports });
      const lines = Object.keys(exports).map((name) => {
        if (typeof exports[name] !== "function") return `export const ${name} = e.${name};`;
        const arity = (exports[name] as { length: number }).length;
        const args = Array.from({ length: arity }, (_, i) => `a${i}`);
        const call =
          arity <= 8 ? `e.${name}(${args.join(", ")})` : `Reflect.apply(e.${name}, undefined, args)`;
        return `export const ${name} = (${arity <= 8 ? args.join(", ") : "...args"}) => ${call};`;
      });
      return {
        contents: `const e = globalThis.${holder};\nexport default e;\n${lines.join("\n")}\n`,
        loader: "js",
      };
    });
  },
});
