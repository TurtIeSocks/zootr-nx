import { commands, type MapObject } from "@/bindings";
import { call } from "@/lib/api";
import { onceEach } from "@/lib/once-each";
import { type Loaded, useLoad } from "@/lib/use-load";

const loadObjects = onceEach((map) => call(commands.mapObjects(map)));

/** Map `map`'s objects: what Link interacts with and its enemy spawns. */
export const useObjects = (map: string): Loaded<MapObject[]> =>
  useLoad(loadObjects, map, true);
