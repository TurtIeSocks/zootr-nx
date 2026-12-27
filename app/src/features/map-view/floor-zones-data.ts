import type { MapLevel } from "@/bindings";
import { commands, type FloorZone } from "@/bindings";
import { call } from "@/lib/api";
import { onceEach } from "@/lib/once-each";
import { type Loaded, useLoad } from "@/lib/use-load";

const loadFloorZones = onceEach((map) => call(commands.mapFloorZones(map)));

/** Map `map`'s floor zones: each room's floor cut by surface. */
export const useFloorZones = (map: string): Loaded<FloorZone[]> =>
  useLoad(loadFloorZones, map, true);

/** How far past its own heights a zone's floor is still taken for its, in
 * m. */
const GIVE = 0.05;

/** The floors a zone lies on, by its `heights`. */
export const zoneLevel = ([low, high]: FloorZone["heights"]): MapLevel => ({
  between: [(low ?? 0) - GIVE, (high ?? 0) + GIVE],
});
