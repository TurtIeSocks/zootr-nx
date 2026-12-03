import { useEffect, useState } from "react";
import { commands, type GameClock } from "@/bindings";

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
      if (live) setClock(found.status === "ok" ? found.data : null);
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
