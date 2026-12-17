import { commands, type MapHook } from "@/bindings";
import { call } from "@/lib/api";
import { onceEach } from "@/lib/once-each";
import { type Loaded, useLoad } from "@/lib/use-load";

const loadHooks = onceEach((map) => call(commands.mapHooks(map)));

/** Map `map`'s hookshot targets, each with the floor in each weapon's
 * reach. */
export const useHooks = (map: string): Loaded<MapHook[]> =>
  useLoad(loadHooks, map, true);
