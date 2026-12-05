import { Locate, LocateFixed, LocateOff } from "lucide-react";
import { useEffect, useRef, useState } from "react";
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
import { atAge, known, type Level, WORLD, xz } from "@/map/levels";
import { useUi } from "@/stores/ui";

/** How often the map asks where Link is, in ms: one question to the hook,
 * answered within a frame. */
const POLL = 250;
/** How far Link goes, in metres, before an always-following map goes back
 * to him. */
const STIR = 0.5;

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
 * the game (the last one seen with no game). `always` (the minimap) is
 * on at his age whatever the settings say, and goes back to him once he
 * moves after a drag or a pick. */
export function useFollow(state: MapState | null, mode: Mode, always = false) {
  const [kept] = useUi.usePath("map.follow");
  const view = kept ?? fresh(mode);
  const dispatch = (action: FollowAction) => step(mode, action);
  /** Where Link is: null with no game, undefined until first asked. */
  const [here, setHere] = useState<Here | null>();
  const [age, setAge] = useState<0 | 1>();
  const [autoSet] = useUi.usePath("mapAuto");
  const auto = always || autoSet;
  const on = always || view.mode !== "off";
  /** Where Link last stood, for `always` to see him move. */
  const was = useRef<readonly [number, number]>(null);
  useEffect(() => {
    if (!state || !(on || auto)) return;
    let live = true;
    const ask = async () => {
      const found = await commands.mapHere();
      if (!live) return;
      setHere(found.status === "ok" ? found.data : null);
      if (found.status !== "ok") return;
      setAge(ageOf(found.data));
      const level = levelOf(state, found.data);
      const at = xz(found.data);
      const moved =
        was.current !== null &&
        Math.hypot(at[0] - was.current[0], at[1] - was.current[1]) > STIR;
      was.current = at;
      step(mode, { type: always && moved ? "back" : "seen", level });
    };
    void ask();
    const timer = setInterval(ask, POLL);
    return () => {
      live = false;
      clearInterval(timer);
      setHere(undefined);
    };
  }, [state, on, auto, mode, always]);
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
