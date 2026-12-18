import type { MapObject } from "@/bindings";
import type { Said } from "@/features/map-view/marks";

/** Each object kind's fill. */
export const KIND_COLOR: Record<string, string> = {
  enemy: "hsl(0 75% 50%)",
  hookshot: "hsl(275 60% 55%)",
  climb: "hsl(30 60% 40%)",
  crawl: "hsl(45 70% 40%)",
  door: "hsl(210 25% 35%)",
  chest: "hsl(45 90% 50%)",
  obstacle: "hsl(15 70% 40%)",
  switch: "hsl(190 80% 45%)",
  torch: "hsl(25 95% 55%)",
  platform: "hsl(160 50% 40%)",
  breakable: "hsl(35 30% 60%)",
  tree: "hsl(120 45% 35%)",
  soil: "hsl(80 45% 35%)",
  person: "hsl(330 60% 55%)",
  item: "hsl(55 90% 50%)",
  sign: "hsl(200 15% 60%)",
  wall: "hsl(300 70% 60%)",
};

/** An object's card: its kind (with what a wall stops), its actor and
 * placement, its room and the floor under it. */
export const objectSaid = (o: MapObject): Said => [
  [
    o.stops ? `${o.kind}: stops ${o.stops}` : o.kind,
    o.label ? `${o.name} (${o.label})` : o.name,
    o.room === null ? "The map's one room" : `Room ${o.room}`,
    o.surface ? `on ${o.surface}` : "on no floor zone",
    `y ${(o.at[1] ?? 0).toFixed(1)}`,
  ],
];
