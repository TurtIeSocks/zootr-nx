import { commands, type MapHook } from "@/bindings";
import { call } from "@/lib/api";
import { onceEach } from "@/lib/once-each";

/** What the Hookshot reach layer shows, with the id its card opens by. */
export interface Target {
  id: string;
  hook: MapHook;
  /** It comes to Link: a check, not a target that takes him to it. */
  comes: boolean;
}

/** A map's hookshot targets. */
export const loadHooks = onceEach((map) => call(commands.mapHooks(map)));

/** A map's checks that come back on a hook or the Boomerang. */
export const loadPickups = onceEach((map) => call(commands.mapPickups(map)));
