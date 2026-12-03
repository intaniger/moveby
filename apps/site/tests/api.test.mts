// The API page (docs-integrator-gaps Phase 1): one entry for each export of the installed package's `index.d.ts`, each
// with a sentence, and the installed version under every page. The export list is read here by a walk of this file's
// own over the declaration files, apart from the site's reader, which uses the type checker.
import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import ts from "typescript";
import { SITE } from "../scripts/samples.mts";
import { SENTENCES } from "../src/lib/api.ts";
import { page, routes } from "./built.mts";

const PACKAGE = join(SITE, "node_modules/@i7r.tech/moveby");

/// The names that a declaration file exports, following each `export * from`.
function exportsOf(path: string): string[] {
  const file = ts.createSourceFile(path, readFileSync(path, "utf8"), ts.ScriptTarget.ESNext, true);
  return file.statements.flatMap((statement): string[] => {
    if (ts.isExportDeclaration(statement)) {
      const clause = statement.exportClause;
      if (clause && ts.isNamedExports(clause)) return clause.elements.map((element) => element.name.text);
      const from = (statement.moduleSpecifier as ts.StringLiteral).text.replace(/\.js$/, ".d.ts");
      return exportsOf(join(dirname(path), from));
    }
    if (!ts.canHaveModifiers(statement)) return [];
    if (!ts.getModifiers(statement)?.some((modifier) => modifier.kind === ts.SyntaxKind.ExportKeyword)) return [];
    if (ts.isVariableStatement(statement)) {
      return statement.declarationList.declarations.map((declaration) => (declaration.name as ts.Identifier).text);
    }
    return [(statement as ts.FunctionDeclaration).name!.text];
  });
}

describe("api", () => {
  test("every export of index.d.ts has one entry", () => {
    // An overloaded function is declared once for each form, and is one export.
    const expected = [...new Set(exportsOf(join(PACKAGE, "dist/index.d.ts")))].sort();
    expect(expected.length).toBeGreaterThanOrEqual(25);
    const html = page("/reference/api/");
    const entries = [...html.matchAll(/<section id="api-(\w+)" data-export="\1">/g)].map((match) => match[1]!);
    expect([...entries].sort()).toEqual(expected);
    // A sentence for each export, and no sentence for a name that the package does not export.
    expect(expected.filter((name) => !SENTENCES[name]?.trim())).toEqual([]);
    expect(Object.keys(SENTENCES).filter((name) => !expected.includes(name))).toEqual([]);
    expect(html).toContain(`This version has ${expected.length} exports.`);
  });

  test("the version line names the installed version", () => {
    const { version } = JSON.parse(readFileSync(join(PACKAGE, "package.json"), "utf8")) as { version: string };
    for (const route of routes()) {
      const lines = [...page(route).matchAll(/<code data-version(?:="")?>([^<]*)<\/code>/g)].map((match) => match[1]);
      expect({ route, lines }).toEqual({ route, lines: [version] });
    }
  });
});
