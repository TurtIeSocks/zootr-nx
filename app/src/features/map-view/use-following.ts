import { useEffect } from "react";
import { commands } from "@/bindings";
import { usePanelStore } from "@/features/map-view/panel-store";
import { same } from "@/lib/api";
import { poll } from "@/lib/poll";

/** How often the map asks which way the game draws its floors, in ms. */
const POLL = 2000;

/** Keeps the map's store told which way the running game draws each
 * dungeon floor it draws several ways, and whether its Water Temple is done,
 * for the pickers to follow. */
export function useFollowingPoll() {
  const store = usePanelStore();

  useEffect(() => {
    let live = true;
    const ask = async () => {
      const found = await commands.mapStates();
      if (!live) return;
      const told = found.status === "ok" ? found.data : null;
      const following = told?.floors ?? null;
      store.setState({ after: told?.after });
      // An unchanged answer keeps the last, so nothing redraws.
      if (!same(following, store.getState().following))
        store.setState({ following });
    };
    const stop = poll(ask, POLL);
    return () => {
      live = false;
      stop();
      store.setState({ following: undefined, after: undefined });
    };
  }, [store]);
}
