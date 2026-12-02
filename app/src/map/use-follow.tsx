import { Locate, LocateFixed, LocateOff } from "lucide-react";
import { useEffect, useState } from "react";
import { commands, type Here, type MapState } from "@/bindings";
import { Button } from "@/components/ui/button";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import {
  ageOf,
  type Follow,
  type FollowAction,
  follow,
  levelOf,
  linkOn,
  type Mode,
} from "@/map/follow";
import { atAge, known, type Level, WORLD } from "@/map/levels";
import { useUi } from "@/stores/ui";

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

/** Follow in a window that hasn't kept one: on the world, in `mode`. */
const fresh = (mode: Mode): Follow => ({ mode, level: WORLD });

/** Steps the window's kept Follow, saving only a change. */
function step(mode: Mode, action: FollowAction) {
  const now = useUi.getPath("map.follow") ?? fresh(mode);
  const next = follow(now, action);
  if (next !== now) useUi.setPath("map.follow", next);
}

/** Follow over `state`, kept in the window's view state so leaving the
 * map and coming back finds it where it was: with Link while following,
 * else the level last shown. The window's first map starts in `mode`.
 * The hook gives the level shown, where Link's mark goes, and the Follow
 * button. It asks where Link is while it's on, following or not, so the
 * mark keeps moving, and while the age is Auto, which shows his age in
 * the game (the last one seen with no game). */
export function useFollow(state: MapState | null, mode: Mode) {
  const [kept] = useUi.usePath("map.follow");
  const view = kept ?? fresh(mode);
  const dispatch = (action: FollowAction) => step(mode, action);
  /** Where Link is: null with no game, undefined until first asked. */
  const [here, setHere] = useState<Here | null>();
  const [age, setAge] = useState<0 | 1>();
  const [auto] = useUi.usePath("mapAuto");
  const on = view.mode !== "off";
  useEffect(() => {
    if (!state || !(on || auto)) return;
    let live = true;
    const ask = async () => {
      const found = await commands.mapHere();
      if (!live) return;
      setHere(found.status === "ok" ? found.data : null);
      if (found.status !== "ok") return;
      setAge(ageOf(found.data));
      step(mode, { type: "seen", level: levelOf(state, found.data) });
    };
    void ask();
    const timer = setInterval(ask, POLL);
    return () => {
      live = false;
      clearInterval(timer);
      setHere(undefined);
    };
  }, [state, on, auto, mode]);
  const look = LOOKS[view.mode];
  const lost = on && here === null;
  const Icon = lost ? LocateOff : look.Icon;
  const shown = state ? known(state, view.level) : view.level;
  const level =
    auto && state && age !== undefined ? atAge(state, shown, age) : shown;
  return {
    level,
    following: view.mode === "following",
    /** A level picked by hand, which stops following. */
    pick: (level: Level) => dispatch({ type: "pick", level }),
    /** The map dragged or zoomed by hand, which stops following. */
    moved: () => dispatch({ type: "moved" }),
    link: on && state && here ? markOf(state, level, here) : null,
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
