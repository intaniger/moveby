import { propertyTables, readSchema } from '$lib/server/schema';

export function load() {
  const atlas = readSchema('atlas');
  const font = readSchema('font');
  return {
    atlasDescription: String(atlas.description),
    fontDescription: String(font.description),
    atlasTables: propertyTables(atlas),
    fontTables: propertyTables(font)
  };
}
