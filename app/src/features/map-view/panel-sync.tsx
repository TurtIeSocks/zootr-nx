import { useLayoutEffect, useMemo } from "react";
import type { MapState } from "@/bindings";
import { matcher } from "@/features/map-view/check-query";
import {
  KNOWN_PATHS,
  usePanel,
  usePanelStore,
} from "@/features/map-view/panel-store";
import { useDevMap } from "@/features/map-view/use-dev-map";
import { shownLevel, useFollowPoll } from "@/features/map-view/use-follow";
import { useFollowingPoll } from "@/features/map-view/use-following";
import { useReveal } from "@/features/map-view/use-reveal";
import { useUnshuffled } from "@/features/map-view/use-unshuffled";
import { inDreamWorld, keepsBoth } from "@/lib/checks/rows";
import { forAge } from "@/lib/map/levels";
import { useRunning } from "@/stores/measure";
import { useShell } from "@/stores/shell";
import { useUi } from "@/stores/ui";

/** Works out what the map draws, once for all its parts, and keeps it in
 * the map's store: the rows each part shows, the level, the areas the
 * reveal setting leaves out, and dev mode. It draws nothing, so a change
 * it makes re-renders only the parts that read what changed. */
export function PanelSync({ state: seeded }: { state: MapState }) {
  const hiddenKinds = useUi((s) => s.mapHiddenKinds);
  const dreamWorld = useUi((s) => s.mapDreamWorld);
  const query = useUi((s) => s.map.query);
  const keptMode = useUi((s) => s.map.follow?.mode);
  const keptLevel = useUi((s) => s.map.follow?.level) ?? null;
  const autoSet = useUi((s) => s.mapAuto);

  const ruler = useShell((s) => s.pages?.ruler) ?? false;

  const store = usePanelStore();
  const bare = usePanel((s) => s.bare);
  const bench = usePanel((s) => s.bench);
  const list = usePanel((s) => s.list);
  const mode = usePanel((s) => s.mode);
  const filterPath = usePanel((s) => s.filter);

  const [filter] = useUi.usePath(filterPath);
  const [known] = useUi.usePath(KNOWN_PATHS[filterPath]);

  const age = usePanel((s) => s.age);
  const { state, all: drawn, doors, view, error } = useDevMap(seeded);
  const unshuffled = useUnshuffled();
  const measuring = useRunning();
  const { hidden, lost } = useReveal(state, view.on);
  useFollowingPoll();

  // The minimap is on at his age whatever the settings say.
  const auto = bare || autoSet;
  const on = bare || (keptMode ?? mode) !== "off";

  // Measuring in the game needs where he is too.
  const asks = on || ruler || measuring;

  useFollowPoll(state, mode, { on: asks, auto, always: bare });

  // Dev mode and the bench draw every check already.
  const beside = !view.on && !bench;

  // Following, each step keeps a level of its own making: one with the
  // same value is the same level, so nothing redraws for it.
  const keptKey = JSON.stringify(keptLevel);

  // biome-ignore lint/correctness/useExhaustiveDependencies: `keptKey` stands for `keptLevel`
  const level = useMemo(
    () => shownLevel(state, keptLevel, auto, age),
    [state, keptKey, auto, age],
  );

  const all = useMemo(
    () => (beside ? [...drawn, ...unshuffled] : drawn),
    [drawn, unshuffled, beside],
  );
  // The age picked leaves out the checks only the other age can get.
  const aged = useMemo(() => all.filter(forAge(level.age)), [all, level.age]);
  // A kind's layer or the Dream World's is off, or the list's search
  // leaves a check out: it gets no pin, no list row, and no share of an
  // area's badge. A check from a seed that kept no kind has no kind's
  // layer to lose, and one it leaves unshuffled has a layer of its own.
  // Without the list there's no search to see, so none applies.
  const layered = useMemo(() => {
    const searched = matcher(list ? query : "", view);
    return aged.filter(
      (r) =>
        (r.unshuffled || !r.spot.kind || !hiddenKinds.includes(r.spot.kind)) &&
        (dreamWorld || !inDreamWorld(r)) &&
        searched(r),
    );
  }, [aged, hiddenKinds, dreamWorld, list, query, view]);
  const rows = useMemo(
    () =>
      view.on || bench ? layered : layered.filter(keepsBoth(filter, known)),
    [layered, filter, known, view.on, bench],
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
