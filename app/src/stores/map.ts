import { create } from "zustand";
import { dotPath } from "zustand-dot";
import { commands, type MapState } from "@/bindings";
import { call, message } from "@/lib/api";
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

/** Loads the map for the open run's seed. Only the latest load is taken. */
let latest = 0;
export async function load() {
  const mine = ++latest;
  try {
    const state = await call(commands.mapState(trackedSource()));
    if (mine !== latest) return;
    useMap.setState({ loaded: true, state, error: undefined });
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
