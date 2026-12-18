import type { FloorZone } from "@/bindings";
import type { Said } from "@/features/map-view/marks";

/** Each floor surface's fill, as the zone's spec names them. */
export const SURFACE_COLOR: Record<string, string> = {
  ground: "hsl(220 8% 55%)",
  water: "hsl(210 75% 50%)",
  "poison water": "hsl(130 60% 40%)",
  "poison bog": "hsl(65 45% 35%)",
  lava: "hsl(25 90% 50%)",
};

/** A number to a tenth: the bindings give a float as `null` when NaN. */
const fixed = (n: number | null | undefined) => (n ?? 0).toFixed(1);

/** A zone's card: its room, its surface, its size and its heights. */
export const zoneSaid = (z: FloorZone): Said => [
  [
    z.room === null
      ? "The map's one room"
      : `Room ${z.room}${z.name ? ` ${z.name}` : ""}`,
    `${z.surface}${z.small ? ", small" : ""}`,
    `${fixed(z.area)} m²`,
    `floor y ${fixed(z.heights[0])} to ${fixed(z.heights[1])}`,
  ],
];
