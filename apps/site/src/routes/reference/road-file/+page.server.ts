import { propertyTables, readSchema } from '$lib/server/schema';

export function load() {
  const schema = readSchema('road');
  return { description: String(schema.description), tables: propertyTables(schema) };
}
