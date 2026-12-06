import { useLayoutEffect, useMemo } from "react";
import type { MapState } from "@/bindings";
import { keeps } from "@/checks/rows";
import { matcher } from "@/map/check-query";
import { forAge } from "@/map/levels";
import { usePanel, usePanelStore } from "@/map/panel-store";
import { useDevMap } from "@/map/use-dev-map";
import { shownLevel, useFollowPoll } from "@/map/use-follow";
import { useReveal } from "@/map/use-reveal";
import { useUi } from "@/stores/ui";

/** Works out what the map draws, once for all its parts, and keeps it in
 * the map's store: the rows each part shows, the level, the areas the
 * reveal setting leaves out, and dev mode. It draws nothing, so a change
 * it makes re-renders only the parts that read what changed. */
export function PanelSync({ state: seeded }: { state: MapState }) {
  const store = usePanelStore();
  const bare = usePanel((s) => s.bare);
  const list = usePanel((s) => s.list);
  const mode = usePanel((s) => s.mode);
  const filterPath = usePanel((s) => s.filter);
  const age = usePanel((s) => s.age);
  const { state, all, doors, view, error } = useDevMap(seeded);
  const [hiddenKinds] = useUi.usePath("mapHiddenKinds");
  const [query] = useUi.usePath("map.query");
  const [filter] = useUi.usePath(filterPath);
  const [kept] = useUi.usePath("map.follow");
  const [autoSet] = useUi.usePath("mapAuto");
  // The minimap is on at his age whatever the settings say.
  const auto = bare || autoSet;
  const on = bare || (kept?.mode ?? mode) !== "off";
  useFollowPoll(state, mode, { on, auto, always: bare });
  // Following, each step keeps a level of its own making: one with the
  // same value is the same level, so nothing redraws for it.
  const keptLevel = kept?.level ?? null;
  const keptKey = JSON.stringify(keptLevel);
  // biome-ignore lint/correctness/useExhaustiveDependencies: `keptKey` stands for `keptLevel`
  const level = useMemo(
    () => shownLevel(state, keptLevel, auto, age),
    [state, keptKey, auto, age],
  );
  const { hidden, lost } = useReveal(state, view.on);
  // The age picked leaves out the checks only the other age can get.
  const aged = useMemo(() => all.filter(forAge(level.age)), [all, level.age]);
  // A kind's layer is off, or the list's search leaves a check out: it
  // gets no pin, no list row, and no share of an area's badge. A check
  // from a seed that kept no kind has no layer to lose. Without the list
  // there's no search to see, so none applies.
  const layered = useMemo(() => {
    const searched = matcher(list ? query : "", view);
    return aged.filter(
      (r) =>
        (!r.spot.kind || !hiddenKinds.includes(r.spot.kind)) && searched(r),
    );
  }, [aged, hiddenKinds, list, query, view]);
  const rows = useMemo(
    () => (view.on ? layered : layered.filter(keeps(filter))),
    [layered, filter, view.on],
  );
  useLayoutEffect(() => {
    store.setState({
      synced: true,
      state,
      all,
      doors,
      layered,
      rows,
      level,
      hidden,
      lost,
      dev: view,
      error,
    });
  }, [
    store,
    state,
    all,
    doors,
    layered,
    rows,
    level,
    hidden,
    lost,
    view,
    error,
  ]);
  return null;
}
