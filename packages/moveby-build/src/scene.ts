// The scene path of a build (decision 4): compile the scene, make its module, read the host table that
// the module carries, check that it is a scene this library draws, and write its types. Each fault of
// the language gets one code per class (decision 11). Each fault of the check names the line of the
// object it is about (decision 12). The build does no lowering, and it does not import the language's
// runtime.
//
//   scene.moveby ─► compileSource ─► toWasm ─► scene.wasm ─► [moveby.host] ─► readHostTable ─► checkScene ─► trackTypes
//   (+ its files)     (the language)                    │          (the binding)                      │
//                                                     └─ a manifest: each output's file:line ────────┘
import { MovebyError } from "@repo/engine-binding/errors";
import {
  HOST_SECTION,
  SCENE_MODULE_ERRORS,
  checkScene,
  readHostTable,
  trackTypes,
  type GatherPlan,
  type HostTable,
} from "@repo/engine-binding/scene-module";
import type {
  Bytecode,
  CompileResult,
  Manifest,
  Resolver,
  ToWasmResult,
  WasmDiagnostic,
} from "@i7r.tech/moveby-lang";
import type { Diagnostic } from "./diagnostics";

/** The two calls of the language that a build makes. The core takes it as an input (`language.ts` holds the real one), so a test can stand in for a compiler that refuses or throws in a way the real one does not. */
export interface SceneCompiler {
  compileSource(
    text: string,
    uri: string,
    options: { resolve?: Resolver },
  ): Promise<CompileResult>;
  toWasm(bytecode: Bytecode): ToWasmResult;
}

/// One scene input: its text, its URI, and the resolver that reads the other files it names.
export interface SceneInput {
  readonly text: string;
  /// The scene file's URI. A `file:` URL when `resolve` reads files: the compiler names the other
  /// files of the program from it, and so does the manifest.
  readonly uri: string;
  /// Reads the files the scene names (`import`, `move`). Without it, a scene that names a file does
  /// not compile.
  readonly resolve?: Resolver;
}

/// A scene that compiled, that passed the check, and whose types are written.
export interface SceneBuilt {
  /// `scene.wasm`.
  readonly bytes: Uint8Array;
  /// `track.d.ts`.
  readonly types: string;
  /// What the scene needs from the page: its assets and its signs.
  readonly plan: GatherPlan;
  /// The language's manifest: each output's `file:line`.
  readonly manifest: Manifest;
}

/// The files of the scene, as the scene path asked for them. `read` holds URIs: the scene's, then each
/// file that its resolver looked for. A file that was not there is among them: the watch follows them.
export interface SceneFiles {
  readonly uri: string;
  readonly read: readonly string[];
  readonly manifest: Manifest;
}

/// Where the language declares an output of the scene.
export interface Declaration {
  /// A `file:` URL.
  readonly file: string;
  readonly line: number;
}

/// The scene path's result: the scene, or its diagnostics. A path that fails read files too, so the
/// watch keeps watching them.
export type SceneResult =
  | { readonly ok: true; readonly scene: SceneBuilt; readonly read: readonly string[] }
  | { readonly ok: false; readonly diagnostics: readonly Diagnostic[]; readonly read: readonly string[] };

/**
 * The scene path, a pure function of the scene's text, its URI, its resolver and the compiler. The
 * first stage that fails gives the diagnostics, and the stages after it do not run: the compile (each
 * of its errors), the module (one refusal), then the check (one fault).
 */
export async function compileScene(scene: SceneInput, compiler: SceneCompiler): Promise<SceneResult> {
  const read: string[] = [scene.uri];
  const given = scene.resolve;
  const resolve: Resolver | undefined = given
    ? async (path, importer) => {
        // Asked for, found or not: a file that was not there is one that its author may still write.
        if (urlOf(path, importer).startsWith("file:")) {
          read.push(urlOf(path, importer));
        }
        return given(path, importer);
      }
    : undefined;
  const failed = (diagnostics: readonly Diagnostic[]): SceneResult => ({
    ok: false,
    diagnostics,
    read,
  });

  let compiled: CompileResult;
  try {
    compiled = await compiler.compileSource(scene.text, scene.uri, { resolve });
  } catch (error) {
    return failed([internalFault(scene.uri, `compileSource threw: ${reasonOf(error)}`)]);
  }
  if (!compiled.ok) {
    return failed(
      compiled.errors.map((error) => ({
        code: "SCENE_COMPILE",
        file: scene.uri,
        // The language's `at` is not a location to parse: it stays inside the message.
        message: error.at ? `${error.at} - ${error.message}` : error.message,
      })),
    );
  }

  let module: ToWasmResult;
  try {
    module = compiler.toWasm(compiled.bytecode);
  } catch (error) {
    return failed([internalFault(scene.uri, `toWasm threw: ${reasonOf(error)}`)]);
  }
  if (!module.ok) {
    return failed([moduleRefusal(scene.uri, module.diagnostic)]);
  }

  const files: SceneFiles = { uri: scene.uri, read, manifest: compiled.manifest };
  let table: HostTable | undefined;
  try {
    table = hostTableOf(module.bytes);
    const plan = checkScene(table);
    return {
      ok: true,
      scene: {
        bytes: module.bytes,
        types: trackTypes(table),
        plan,
        manifest: compiled.manifest,
      },
      read,
    };
  } catch (error) {
    if (!(error instanceof MovebyError)) throw error;
    return failed([checkFault(error, table, files)]);
  }
}

/// Where the language declares the output `name`: the `file:line` of the manifest, with the file
/// resolved to one the path read. `undefined` when the manifest does not name the output.
export function declarationOf(name: string, files: SceneFiles): Declaration | undefined {
  const at = files.manifest.outputs.find((output) => output.name === name)?.at;
  if (at === undefined) return undefined;
  const colon = at.lastIndexOf(":");
  const line = Number(at.slice(colon + 1));
  // A label can hold no line only when the language changed its `at`: then the file alone is the most
  // that the source gives.
  if (colon < 1 || !Number.isInteger(line) || line < 1) return undefined;
  return { file: fileOfLabel(at.slice(0, colon), files), line };
}

/// The host table of a module's bytes: the section that the page reads at load, read by the page's own
/// reader. So the build checks the bytes that ship.
function hostTableOf(bytes: Uint8Array): HostTable {
  let module: WebAssembly.Module;
  try {
    // The DOM's BufferSource names ArrayBufferView<ArrayBuffer>; a file read gives
    // Uint8Array<ArrayBufferLike>. A module file is plain-buffer backed.
    module = new WebAssembly.Module(bytes as BufferSource);
  } catch (error) {
    // Bytes that are no WebAssembly at all: not a scene module this library reads (`loadTrack`'s rule).
    throw new MovebyError("SCENE_HOST", `${SCENE_MODULE_ERRORS.SCENE_HOST} (${reasonOf(error)})`);
  }
  const [section] = WebAssembly.Module.customSections(module, HOST_SECTION);
  if (!section) {
    throw new MovebyError(
      "SCENE_HOST",
      `${SCENE_MODULE_ERRORS.SCENE_HOST} (the module has no ${HOST_SECTION} section)`,
    );
  }
  return readHostTable(new Uint8Array(section));
}

/// A fault of the check, as a diagnostic. The check names what it is about before the first `:` of its
/// detail: an object (`tree_1: …`), or a leaf of one (`tree_1.roll: …`). A leaf is mapped to its object
/// by `firstLeaf` and `leafCount`, never by a split at a dot: an object's name can hold one. When the
/// read finds no object, the line is the scene file alone.
function checkFault(error: MovebyError, table: HostTable | undefined, files: SceneFiles): Diagnostic {
  const base = SCENE_MODULE_ERRORS[error.code as keyof typeof SCENE_MODULE_ERRORS];
  if (!table || base === undefined || !error.message.startsWith(`${base} (`)) {
    return { code: error.code, file: files.uri, message: error.message };
  }
  const detail = error.message.slice(base.length + 2, -1);
  const colon = detail.indexOf(":");
  const subject = colon < 0 ? detail : detail.slice(0, colon);
  const leaf = table.leaves.indexOf(subject);
  const object =
    table.objects.find((candidate) => candidate.name === subject) ??
    table.objects.find(
      (candidate) => leaf >= candidate.firstLeaf && leaf < candidate.firstLeaf + candidate.leafCount,
    );
  const at = object && declarationOf(object.name, files);
  return at
    ? { code: error.code, file: at.file, line: at.line, message: error.message }
    : { code: error.code, file: files.uri, message: error.message };
}

/// The file that a label of the manifest names. The language labels a file by its path from the folder
/// of the root scene, or by its name alone when the file is outside that folder (`labelsOf`, the
/// language's `src/modules.ts`). So: the read file at that path, else the read file of that name, else
/// the path under the folder of the scene.
function fileOfLabel(label: string, files: SceneFiles): string {
  const folder = files.uri.slice(0, files.uri.lastIndexOf("/") + 1);
  const decoded = (text: string): string => {
    try {
      return decodeURIComponent(text);
    } catch {
      return text;
    }
  };
  const wanted = decoded(label);
  const inside = files.read.find(
    (uri) => uri.startsWith(folder) && decoded(uri.slice(folder.length)) === wanted,
  );
  const found =
    inside ?? files.read.find((uri) => decoded(uri.slice(uri.lastIndexOf("/") + 1)) === wanted);
  return found ?? folder + label;
}

/// The URI of a file that the resolver read. The compiler resolves a path by the rules of a relative
/// URL, from the file that wrote it.
function urlOf(path: string, importer: string): string {
  try {
    return new URL(path, importer).href;
  } catch {
    return path;
  }
}

/// One code per class of a refusal of the module (decision 11). A kind that is none of the language's
/// known classes is a fault inside the compiler: `SCENE_INTERNAL`.
function moduleRefusal(file: string, diagnostic: WasmDiagnostic): Diagnostic {
  const { message } = diagnostic;
  switch (diagnostic.kind) {
    case "depth":
      return { code: "SCENE_DEPTH", file, message };
    case "too_many_params":
    case "too_many_locals":
    case "body_too_long":
      return { code: "SCENE_LIMIT", file, message: `${diagnostic.kind}: ${message}` };
    case "verify":
      return { code: "SCENE_VERIFY", file, message: `${diagnostic.code}: ${message}` };
    default:
      return { code: "SCENE_INTERNAL", file, message: `toWasm answered ${String(diagnostic.kind)}: ${message}` };
  }
}

function internalFault(file: string, message: string): Diagnostic {
  return { code: "SCENE_INTERNAL", file, message };
}

function reasonOf(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}
