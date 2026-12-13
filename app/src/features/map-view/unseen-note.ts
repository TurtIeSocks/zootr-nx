import type { Area } from "@/bindings";
import { isDungeon } from "@/lib/map/levels";

/** Why Show hides `area`: its map not found yet, or not visited yet. */
export const unseenNote = (area: Area) =>
  isDungeon(area) ? "map not found yet" : "not visited yet";
