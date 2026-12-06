import { useEffect, useMemo, useState } from "react";
import { commands, type MapState, type Unseen } from "@/bindings";
import { same } from "@/map/panel-store";
import { hiddenAreas } from "@/map/reveal";
import { useUi } from "@/stores/ui";

/** How often the map asks what Link has found and been to, in ms. */
const POLL = 2000;

const NONE: Unseen = { unmapped: [], unvisited: [] };

/** The areas the reveal setting leaves out of `state` while a game runs,
 * and whether it can't tell for want of a game, when none are left out.
 * Dev mode leaves none out. */
export function useReveal(state: MapState | null, dev = false) {
  const [setting] = useUi.usePath("mapReveal");
  const reveal = dev ? "all" : setting;
  /** What the game would leave out: null with no game. */
  const [unseen, setUnseen] = useState<Unseen | null>(NONE);
  const on = reveal !== "all";
  useEffect(() => {
    if (!on) return;
    let live = true;
    const ask = async () => {
      const found = await commands.mapUnseen();
      if (!live) return;
      const next = found.status === "ok" ? found.data : null;
      // An unchanged answer keeps the last, so nothing redraws.
      setUnseen((last) => (same(last, next) ? last : next));
    };
    void ask();
    const timer = setInterval(ask, POLL);
    return () => {
      live = false;
      clearInterval(timer);
      setUnseen(NONE);
    };
  }, [on]);
  const hidden = useMemo(
    () => hiddenAreas(state?.areas ?? [], reveal, unseen ?? NONE),
    [state, reveal, unseen],
  );
  return { hidden, lost: on && unseen === null };
}
