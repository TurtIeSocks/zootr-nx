import { useEffect, useReducer, useState } from "react";
import { commands, type Here, type MapState } from "@/bindings";
import { Button } from "@/components/ui/button";
import { follow, levelOf, linkOn } from "@/map/follow";
import { type Level, WORLD } from "@/map/levels";

/** How often the map asks where Link is, in ms. */
const POLL = 1000;

/** Follow over `state`: the level shown, where Link's mark goes, and the
 * Follow button. It asks where Link is while not following too, so the
 * mark keeps moving. */
export function useFollow(state: MapState | null, following: boolean) {
  const [view, dispatch] = useReducer(follow, { following, level: WORLD });
  /** Where Link is: null with no game, undefined until first asked. */
  const [here, setHere] = useState<Here | null>();
  useEffect(() => {
    if (!state) return;
    let live = true;
    const ask = async () => {
      const found = await commands.mapHere();
      if (!live) return;
      setHere(found.status === "ok" ? found.data : null);
      if (found.status === "ok")
        dispatch({ type: "seen", level: levelOf(state, found.data) });
    };
    void ask();
    const timer = setInterval(ask, POLL);
    return () => {
      live = false;
      clearInterval(timer);
    };
  }, [state]);
  return {
    level: view.level,
    /** A level picked by hand, which stops following. */
    pick: (level: Level) => dispatch({ type: "pick", level }),
    link: state && here ? linkOn(state, view.level, here) : null,
    button: (
      <Button
        size="sm"
        variant={view.following ? "secondary" : "ghost"}
        aria-pressed={view.following}
        onClick={() =>
          dispatch({
            type: "follow",
            level: state && here ? levelOf(state, here) : null,
          })
        }
      >
        {view.following && here === null ? "No game" : "Follow"}
      </Button>
    ),
  };
}
