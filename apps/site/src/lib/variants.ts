// The playground's variants: each folder under samples/ with a variant.json. The id of a variant is its
// folder's name; its track and scene module are in static/tracks/<id>/, copied there by the site's build.
export interface VariantInput {
  name: string;
  /// `position`: a slider over the track's length. `clock`: seconds, run or paused. `slider`: a range of its own.
  kind: "position" | "clock" | "slider";
  min?: number;
  max?: number;
  step?: number;
  initial?: number;
}

export interface VariantAsset {
  name: string;
  cell: number;
  width: number;
  height: number;
}

export interface Variant {
  id: string;
  title: string;
  summary: string;
  /// True when the scene writes a light value (`light()`, `ambient_*` or `sky_*`). Such a track needs `lighting()`
  /// in its layer list, and any other track refuses it (`LAYER_MISSING`): `tests/playground.test.mts` keeps the flag
  /// equal to the scene.
  lighting?: boolean;
  assets: VariantAsset[];
  inputs: VariantInput[];
}

const MANIFESTS = import.meta.glob("/samples/**/variant.json", {
  eager: true,
  import: "default",
}) as Record<string, Omit<Variant, "id">>;

export const VARIANTS: Variant[] = Object.entries(MANIFESTS)
  .map(([path, manifest]) => ({ id: path.split("/").at(-2)!, ...manifest }))
  .sort((a, b) =>
    a.id === "quick-start"
      ? -1
      : b.id === "quick-start"
        ? 1
        : a.id.localeCompare(b.id),
  );

export const LAYERS = [
  "backdrop",
  "road",
  "field",
  "sky",
  "scenery",
  "text",
  "lighting",
] as const;
export type LayerName = (typeof LAYERS)[number];

/// The layers a variant can list: the six that every track accepts, and `lighting` for a lit track only.
export const layersOf = (variant: Variant): LayerName[] =>
  LAYERS.filter((name) => name !== "lighting" || variant.lighting === true);
