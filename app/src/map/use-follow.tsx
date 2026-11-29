import { Locate, LocateFixed, LocateOff } from "lucide-react";
import { useEffect, useReducer, useState } from "react";
import { commands, type Here, type MapState } from "@/bindings";
import { Button } from "@/components/ui/button";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { follow, levelOf, linkOn, type Mode } from "@/map/follow";
import { type Level, WORLD } from "@/map/levels";

/** How often the map asks where Link is, in ms. */
const POLL = 1000;

/** What the button shows in each mode: its look, icon, name and tooltip. */
const LOOKS = {
  off: {
    variant: "secondary",
    Icon: Locate,
    name: "Follow",
    tip: "Follow Link",
  },
  following: {
    variant: "default",
    Icon: LocateFixed,
    name: "Following",
    tip: "Following Link. Click to stop",
  },
  on: {
    variant: "selected",
    Icon: Locate,
    name: "Follow",
    tip: "Back to Link",
  },
} as const;

/** Where `level` draws Link's mark and which way it points, if at all. */
function markOf(state: MapState, level: Level, here: Here) {
  const at = linkOn(state, level, here);
  return at && { x: at[0], z: at[1], yaw: here.yaw ?? 0 };
}

/** Follow over `state`, starting in `mode`: the level shown, where Link's
 * mark goes, and the Follow button. It asks where Link is while it's on,
 * following or not, so the mark keeps moving. */
export function useFollow(state: MapState | null, mode: Mode) {
  const [view, dispatch] = useReducer(follow, { mode, level: WORLD });
  /** Where Link is: null with no game, undefined until first asked. */
  const [here, setHere] = useState<Here | null>();
  const on = view.mode !== "off";
  useEffect(() => {
    if (!state || !on) return;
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
      setHere(undefined);
    };
  }, [state, on]);
  const look = LOOKS[view.mode];
  const lost = on && here === null;
  const Icon = lost ? LocateOff : look.Icon;
  return {
    level: view.level,
    following: view.mode === "following",
    /** A level picked by hand, which stops following. */
    pick: (level: Level) => dispatch({ type: "pick", level }),
    /** The map dragged or zoomed by hand, which stops following. */
    moved: () => dispatch({ type: "moved" }),
    link: on && state && here ? markOf(state, view.level, here) : null,
    /** An icon button for over the map, its state in its tooltip. */
    button: (
      <Tooltip>
        <TooltipTrigger asChild>
          <Button
            size="icon-sm"
            variant={look.variant}
            className="shadow-md"
            aria-label={lost ? "No game" : look.name}
            aria-pressed={view.mode === "following"}
            onClick={() =>
              dispatch({
                type: "button",
                level: state && here ? levelOf(state, here) : null,
              })
            }
          >
            <Icon />
          </Button>
        </TooltipTrigger>
        <TooltipContent side="left">
          {lost ? "No game running" : look.tip}
        </TooltipContent>
      </Tooltip>
    ),
  };
}
