import { commands, type FloorZone } from "@/bindings";
import { call } from "@/lib/api";
import { onceEach } from "@/lib/once-each";
import { type Loaded, useLoad } from "@/lib/use-load";

const loadFloorZones = onceEach((map) => call(commands.mapFloorZones(map)));

/** Map `map`'s floor zones: each room's floor cut by surface. */
export const useFloorZones = (map: string): Loaded<FloorZone[]> =>
  useLoad(loadFloorZones, map, true);
