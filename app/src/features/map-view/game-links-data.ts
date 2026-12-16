import { commands, type GameLink } from "@/bindings";
import { call } from "@/lib/api";
import { type Loaded, useLoad } from "@/lib/use-load";

/** Each map's read, once a session: the dump doesn't change under it. A
 * failed read is asked again next time. */
const read = new Map<string, Promise<Record<string, GameLink[]>>>();

function loadGameLinks(map: string) {
  const had = read.get(map);
  if (had) return had;
  const load = call(commands.mapGameLinks(map));
  read.set(map, load);
  load.catch(() => read.get(map) === load && read.delete(map));
  return load;
}

/** Map `map`'s ways between the game's rooms, by the floor each leaves. */
export const useGameLinks = (map: string): Loaded<Record<string, GameLink[]>> =>
  useLoad(loadGameLinks, map, true);
