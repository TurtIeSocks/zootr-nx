import { useEffect, useRef } from "react";
import { commands, type MapState } from "@/bindings";
import {
  type PanelState,
  usePanelStore,
} from "@/features/map-view/panel-store";
import { same } from "@/lib/api";
import {
  ageOf,
  type Follow,
  type FollowAction,
  follow,
  levelOf,
  type Mode,
} from "@/lib/map/follow";
import { atAge, known, type Level, WORLD, xz } from "@/lib/map/levels";
import { poll } from "@/lib/poll";
import { useUi } from "@/stores/ui";

/** How often the map asks where Link is, in ms: one question to the hook,
 * answered within a frame. */
const POLL = 250;
/** How far Link goes, in metres, before an always-following map goes back
 * to him. */
const STIR = 0.5;

/** Steps the window's kept Follow, saving only a change. A window that
 * hasn't kept one starts on the world, in `mode`. */
export function step(mode: Mode, action: FollowAction) {
  const now: Follow = useUi.getPath("map.follow") ?? { mode, level: WORLD };
  const next = follow(now, action);
  if (next !== now) useUi.setPath("map.follow", next);
}

/** The level a map shows: the kept one (the world with none kept), and
 * while `auto`, at Link's age once the game has said it. */
export function shownLevel(
  state: MapState,
  kept: Level | null,
  auto: boolean,
  age: 0 | 1 | undefined,
): Level {
  const shown = known(state, kept ?? WORLD);
  return auto && age !== undefined ? atAge(state, shown, age) : shown;
}

/** The level Link is on, none while it isn't known. */
export const linkLevel = ({ state, here }: PanelState) =>
  here ? levelOf(state, here) : null;

/** The window's Follow mode, or `mode` before it has kept one. */
export const useMode = (mode: Mode): Mode =>
  useUi((s) => s.map.follow?.mode) ?? mode;

/** Asks where Link is while `on`, following or not, so his mark keeps
 * moving, and while `auto`, which shows his age in the game (the last one
 * seen with no game). What it finds goes in the map's store, and only once
 * it changes. `always` (the minimap) goes back to him once he moves after
 * a drag or a pick. */
export function useFollowPoll(
  state: MapState,
  mode: Mode,
  { on, auto, always }: { on: boolean; auto: boolean; always: boolean },
) {
  const store = usePanelStore();
  /** Where Link last stood, for `always` to see him move. */
  const was = useRef<readonly [number, number]>(null);

  useEffect(() => {
    if (!(on || auto)) return;
    let live = true;
    const ask = async () => {
      const found = await commands.mapHere();
      if (!live) return;
      const here = found.status === "ok" ? found.data : null;
      if (!same(here, store.getState().here)) store.setState({ here });
      if (!here) return;
      if (ageOf(here) !== store.getState().age)
        store.setState({ age: ageOf(here) });
      const level = levelOf(state, here);
      const at = xz(here);
      const moved =
        was.current !== null &&
        Math.hypot(at[0] - was.current[0], at[1] - was.current[1]) > STIR;
      was.current = at;
      step(mode, { type: always && moved ? "back" : "seen", level });
    };
    const stop = poll(ask, POLL);
    return () => {
      live = false;
      stop();
      store.setState({ here: undefined });
    };
  }, [store, state, on, auto, mode, always]);
}
