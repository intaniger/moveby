// The API page's entries. The export list and each signature come from the installed package's `.d.ts`, read with the
// TypeScript checker at build time. Nothing about a signature is typed here. The sentences are in `$lib/api.ts`.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import ts from 'typescript';

export interface ApiEntry {
  name: string;
  /// The declaration as the package ships it, without its comments, its private members and its constructor.
  signature: string;
  /// The page section that shows a sample which imports this name, when one does.
  usedIn: string | null;
}

/// The samples that import the package, each with the page section that shows it. The order picks the link.
const SHOWN: [sample: string, href: string][] = [
  ['quick-start/main.ts', '/quick-start/#showing'],
  ['quick-start/layers/layers.ts', '/quick-start/#layers'],
  ['quick-start/smallest-road/driving.ts', '/quick-start/#driving'],
  ['quick-start/errors.ts', '/quick-start/#errors'],
  ['app/src/main.ts', '/vite/#urls']
];

/// The names a sample imports from the package.
function imported(sample: string): string[] {
  const text = readFileSync(join(process.cwd(), 'samples', sample), 'utf8');
  const file = ts.createSourceFile(sample, text, ts.ScriptTarget.ESNext);
  return file.statements.flatMap((statement) => {
    if (!ts.isImportDeclaration(statement)) return [];
    if ((statement.moduleSpecifier as ts.StringLiteral).text !== '@i7r.tech/moveby') return [];
    const bindings = statement.importClause?.namedBindings;
    return bindings && ts.isNamedImports(bindings) ? bindings.elements.map((element) => (element.propertyName ?? element.name).text) : [];
  });
}

/// A class as a page may use it: no constructor (the package exports `Track` as a type only) and no private member.
function publicClass(node: ts.ClassDeclaration, keepConstructor: boolean): ts.ClassDeclaration {
  const members = node.members.filter(
    (member) =>
      !(ts.getCombinedModifierFlags(member) & ts.ModifierFlags.Private) && (keepConstructor || !ts.isConstructorDeclaration(member))
  );
  return ts.factory.updateClassDeclaration(node, node.modifiers, node.name, node.typeParameters, node.heritageClauses, members);
}

export function apiEntries(): ApiEntry[] {
  const entry = join(process.cwd(), 'node_modules/@i7r.tech/moveby/dist/index.d.ts');
  const program = ts.createProgram([entry], {
    target: ts.ScriptTarget.ESNext,
    module: ts.ModuleKind.ESNext,
    moduleResolution: ts.ModuleResolutionKind.Bundler,
    noEmit: true,
    types: []
  });
  const checker = program.getTypeChecker();
  const source = program.getSourceFile(entry);
  const root = source && checker.getSymbolAtLocation(source);
  if (!root) throw new Error(`no module at ${entry}`);
  const printer = ts.createPrinter({ removeComments: true });
  const shown = SHOWN.map(([sample, href]) => ({ href, names: imported(sample) }));

  return checker.getExportsOfModule(root).map((exported) => {
    const name = exported.getName();
    const symbol = exported.flags & ts.SymbolFlags.Alias ? checker.getAliasedSymbol(exported) : exported;
    // An export by value can be constructed; one by type only cannot.
    const typeOnly = exported.declarations?.some((node) => ts.isExportSpecifier(node) && (node.isTypeOnly || node.parent.parent.isTypeOnly));
    // An overloaded function has one declaration for each of its forms.
    const signature = (symbol.declarations ?? [])
      .map((declaration) => {
        // A `const` is printed from its statement, which holds the `const` keyword.
        let node: ts.Node = ts.isVariableDeclaration(declaration) ? declaration.parent.parent : declaration;
        const file = declaration.getSourceFile();
        if (ts.isClassDeclaration(node)) node = publicClass(node, !typeOnly);
        return printer.printNode(ts.EmitHint.Unspecified, node, file).replace(/^export (declare )?/, '');
      })
      .join('\n');
    return { name, signature, usedIn: shown.find((sample) => sample.names.includes(name))?.href ?? null };
  });
}
