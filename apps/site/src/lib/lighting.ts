// The lighting page's own data: the windows of `samples/lighting/night-ride/scene.moveby` that its steps show, and the
// worked example of one lamp. The page and `tests/lighting.test.mts` both read this file, so no number is copied.

/// The lines of the scene file (1-based, both included) that each step shows. A test pins the first line of each window.
export const WINDOWS: Record<'ambient' | 'lamp' | 'beam' | 'images', [number, number]> = {
  ambient: [8, 12],
  lamp: [14, 19],
  beam: [49, 57],
  images: [59, 62]
};

/// The lamp of the worked example. It is white, it hangs 5 m over the road, and it reaches 13 m: the distance from
/// the lamp to the ground 12 m to the side is exactly 13 m (5, 12, 13), so the pool ends at a whole number.
export const LAMP = { height: 5, radius: 13 } as const;
/// The colour that a pixel keeps where no light reaches it, and the road's colour: one grey for each of red, green and blue.
export const AMBIENT = 0.1;
export const ROAD = 0.5;
/// The points of the example: metres from the foot of the lamp, along the ground.
export const SIDES = [0, 6, 9, 12] as const;

/// The part of the lamp's colour that reaches a ground point `side` metres from its foot: reach², the falloff of
/// `light.glsl` (`reach = max(0, 1 - (distance / radius)²)`, squared once more). It is 1 at the lamp, 0 at the radius.
export function reachSquared(side: number): number {
  const distanceSquared = LAMP.height ** 2 + side ** 2;
  const reach = Math.max(0, 1 - distanceSquared / LAMP.radius ** 2);
  return reach * reach;
}

/// The light at that point: the ambient colour plus the lamp's part.
export const lightAt = (side: number): number => AMBIENT + reachSquared(side);

/// The colour of the road there: the road's colour times the light (GL clamps the product at 1).
export const roadAt = (side: number): number => Math.min(1, ROAD * lightAt(side));
