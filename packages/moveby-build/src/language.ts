// The language itself: the compiler that the command uses (decision 87). The core of a build takes a
// `SceneCompiler` and asks nothing else, so only the shell and the tests import this module.
import { compileSource, toWasm } from "@i7r.tech/moveby-lang";
import type { SceneCompiler } from "./scene";

/** moveby-lang, as the command uses it. */
export const language: SceneCompiler = { compileSource, toWasm };
