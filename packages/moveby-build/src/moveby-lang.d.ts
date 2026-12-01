// The types of the language's compiler, as this package reads them.
//
// The compiler is a git dependency (decision 87). Under bun it loads its TypeScript source, and `tsc`
// cannot read that source under this package's flags. So the names the build uses are declared here,
// from the compiler's own declarations at the commit that `package.json` names: `src/index.ts`,
// `src/compile.ts` and `src/wasm.ts` of moveby-lang. **The cost:** this is a second home for those
// types. They can drift with no warning. The names the build does not read are left out.

declare module "moveby-lang" {
  /** One error or warning of the compiler. `at` is not reliably a location: do not parse it. */
  export interface Diagnostic {
    message: string;
    at?: string;
  }
  /** One output of the manifest, as the build reads it: its name, and `file:line` of its declaration. */
  export interface ManifestOutput {
    name: string;
    type: "field" | "object";
    at: string;
  }
  export interface Manifest {
    kinds: string[];
    dynamic: string[];
    using: string[];
    outputs: ManifestOutput[];
  }
  /** The bytecode. The build only hands it from `compileSource` to `toWasm`. */
  export type Bytecode = unknown;
  export type CompileResult =
    | { ok: true; bytecode: Bytecode; manifest: Manifest; warnings: Diagnostic[] }
    | { ok: false; errors: Diagnostic[]; warnings: Diagnostic[] };
  /**
   * Why `toWasm` refused a program. `kind` is `depth`, one of the three limits of the WebAssembly
   * engine, `bad_branch_shape` (a fault inside the compiler), or `verify` with a stable `code`.
   */
  export type WasmDiagnostic = Diagnostic &
    (
      | { kind: "depth" | "too_many_params" | "too_many_locals" | "body_too_long" | "bad_branch_shape" }
      | { kind: "verify"; code: string }
    );
  export type ToWasmResult = { ok: true; bytes: Uint8Array } | { ok: false; diagnostic: WasmDiagnostic };
  /**
   * Reads one file the program names. `path` is the path as the program wrote it, and `importer` is the
   * URI of the file that wrote it. No text says that the host has no such file.
   */
  export type Resolver = (
    path: string,
    importer: string,
  ) => string | undefined | null | Promise<string | undefined | null>;
  export interface CompileSourceOptions {
    resolve?: Resolver;
  }
  export function compileSource(
    text: string,
    uri?: string,
    options?: CompileSourceOptions,
  ): Promise<CompileResult>;
  export function toWasm(bytecode: Bytecode, options?: { stats?: boolean }): ToWasmResult;
}
