import { commands, type GameLink } from "@/bindings";
import { call } from "@/lib/api";
import { onceEach } from "@/lib/once-each";
import { type Loaded, useLoad } from "@/lib/use-load";

const loadGameLinks = onceEach((map) => call(commands.mapGameLinks(map)));

/** Map `map`'s ways between the game's rooms. */
export const useGameLinks = (map: string): Loaded<GameLink[]> =>
  useLoad(loadGameLinks, map, true);
