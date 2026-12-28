import { create } from "zustand";
import { dotPath } from "zustand-dot";
import { commands, type MapState } from "@/bindings";
import { call, keep, message } from "@/lib/api";
import { once } from "@/stores/once";
import { onTracked, trackedSource } from "@/stores/tracked";

/** The map's pictures, pins and doors for the open run's seed. */
interface MapStore {
  loaded: boolean;
  state: MapState | null;
  /** Why the last load failed. */
  error?: string;
}

/** The map store. Start it with {@link init}. */
export const useMap = create<MapStore>()(
  dotPath((): MapStore => ({ loaded: false, state: null })),
);

/** `next` with each part that says the same as `had`'s still `had`'s, or
 * `had` itself where nothing changed: a reshuffle redraws only what it
 * moved. */
function kept(had: MapState | null, next: MapState): MapState {
  if (!had) return next;
  const parts = Object.entries(next).map(([k, part]) => [
    k,
    keep(part as unknown)(had[k as keyof MapState]),
  ]);
  const same = parts.every(([k, part]) => part === had[k as keyof MapState]);
  return same ? had : (Object.fromEntries(parts) as MapState);
}

/** Loads the map for the open run's seed. Only the latest load is taken. */
let latest = 0;
export async function load() {
  const mine = ++latest;
  try {
    const state = await call(commands.mapState(trackedSource()));
    if (mine !== latest) return;
    useMap.setState((s) => ({
      loaded: true,
      state: kept(s.state, state),
      error: undefined,
    }));
  } catch (e) {
    if (mine === latest) useMap.setState({ loaded: true, error: message(e) });
  }
}

/** Loads now and again whenever the open run or its seed changes. */
const started = once(async () => {
  const unsubscribe = onTracked(() => void load());
  await load();
  return unsubscribe;
});

export const { init, stop } = started;
