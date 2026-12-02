// The road, atlas and font pages' rows. One home for the keys: the workspace's JSON schemas,
// `packages/moveby-build/*.schema.json` (decision 113). A page lists every key of every `properties` map,
// in the schema's own order, and links a `$ref` to the table of the shape it names.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

type Json = { [key: string]: unknown };

export interface PropertyRow {
  key: string;
  required: boolean;
  type: string;
  /// The `#/$defs/…` pointer of the shape this key's type names, when that shape has a table of its own.
  link?: string;
  default?: string;
  description?: string;
}

export interface PropertyTable {
  /// The JSON pointer of the schema node that owns these keys: `#`, `#/$defs/segment`, `#/properties/common`.
  pointer: string;
  title: string;
  description?: string;
  rows: PropertyRow[];
}

export type SchemaName = 'road' | 'atlas' | 'font';

export function readSchema(name: SchemaName): Json {
  const path = join(process.cwd(), '../../packages/moveby-build', `${name}.schema.json`);
  return JSON.parse(readFileSync(path, 'utf8')) as Json;
}

const isObject = (value: unknown): value is Json => typeof value === 'object' && value !== null && !Array.isArray(value);

/// The node a pointer such as `#/$defs/segment` names.
function resolve(root: Json, pointer: string): Json | undefined {
  let node: unknown = root;
  for (const part of pointer.replace(/^#\/?/, '').split('/').filter(Boolean)) {
    node = isObject(node) ? node[part] : undefined;
  }
  return isObject(node) ? node : undefined;
}

/// A short reading of a node's type: `integer, 1 to 8`, `"dashed" | "solid" | "double"`, `array of segment`.
function typeOf(root: Json, node: Json): string {
  if (typeof node.$ref === 'string') return node.$ref.split('/').at(-1)!;
  if (Array.isArray(node.enum)) return node.enum.map((value) => JSON.stringify(value)).join(' | ');
  if ('const' in node) return `${node.type ?? 'value'} = ${JSON.stringify(node.const)}`;
  if (Array.isArray(node.anyOf)) return node.anyOf.filter(isObject).map((part) => typeOf(root, part)).join(' or ');
  if (node.type === 'array') {
    if (Array.isArray(node.prefixItems)) {
      return `array [${node.prefixItems.filter(isObject).map((part) => typeOf(root, part)).join(', ')}]`;
    }
    return isObject(node.items) ? `array of ${typeOf(root, node.items)}` : 'array';
  }
  if (node.type === 'object' && isObject(node.additionalProperties)) {
    return `object of ${typeOf(root, node.additionalProperties)}`;
  }
  const min = node.minimum ?? node.exclusiveMinimum;
  const max = node.maximum;
  const range = min !== undefined && max !== undefined ? `, ${min} to ${max}` : min !== undefined ? `, at least ${min}` : '';
  const pattern = typeof node.pattern === 'string' ? `, matches ${node.pattern}` : '';
  return `${typeof node.type === 'string' ? node.type : 'any'}${range}${pattern}`;
}

function rowOf(root: Json, key: string, node: Json, required: boolean): PropertyRow {
  const target = typeof node.$ref === 'string' ? resolve(root, node.$ref) : undefined;
  const describing = typeof node.description === 'string' ? node.description : target?.description;
  const linked = target && isObject(target.properties) ? (node.$ref as string) : undefined;
  return {
    key,
    required,
    type: typeOf(root, node),
    ...(linked ? { link: linked } : {}),
    ...('default' in node ? { default: JSON.stringify(node.default) } : {}),
    ...(typeof describing === 'string' ? { description: describing } : {})
  };
}

/// Every node that owns a `properties` map, in document order, as a table. Walks the whole schema: the
/// root, each `$defs` entry, and each inline object (`common` in the font schema).
export function propertyTables(schema: Json): PropertyTable[] {
  const tables: PropertyTable[] = [];
  const visit = (node: Json, pointer: string) => {
    if (isObject(node.properties)) {
      const required = new Set(Array.isArray(node.required) ? node.required : []);
      const title = pointer === '#' ? String(schema.title ?? 'Top level') : pointer.split('/').at(-1)!;
      tables.push({
        pointer,
        title,
        ...(typeof node.description === 'string' ? { description: node.description } : {}),
        rows: Object.entries(node.properties)
          .filter((entry): entry is [string, Json] => isObject(entry[1]))
          .map(([key, value]) => rowOf(schema, key, value, required.has(key)))
      });
    }
    for (const [key, value] of Object.entries(node)) {
      if (isObject(value)) visit(value, `${pointer}/${key}`);
    }
  };
  visit(schema, '#');
  return tables;
}
