import { useEffect, useState } from "react";
import { commands, type GameClock } from "@/bindings";
import { keep } from "@/lib/api";

/** How often the map reads the clock, in ms. */
const POLL = 1000;

/** What the game's clock reads, asked again every second while the map is
 * shown: null when there's no game to read. Its own read, so it works with
 * Follow off. */
export function useClock(): GameClock | null {
  const [clock, setClock] = useState<GameClock | null>(null);

  useEffect(() => {
    let live = true;
    const ask = async () => {
      const found = await commands.gameClock();
      // An unchanged answer keeps the last, so a clock that hasn't moved
      // doesn't redraw the map that reads it every beat.
      if (live) setClock(keep(found.status === "ok" ? found.data : null));
    };
    void ask();
    const timer = setInterval(ask, POLL);
    return () => {
      live = false;
      clearInterval(timer);
    };
  }, []);

  return clock;
}
