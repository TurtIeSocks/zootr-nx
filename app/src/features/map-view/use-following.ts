import { useEffect } from "react";
import { commands } from "@/bindings";
import { usePanelStore } from "@/features/map-view/panel-store";
import { same } from "@/lib/api";

/** How often the map asks which way the game draws its floors, in ms. */
const POLL = 2000;

/** Keeps the map's store told which way the running game draws each
 * dungeon floor it draws several ways, for the floor pickers to follow. */
export function useFollowingPoll() {
  const store = usePanelStore();

  useEffect(() => {
    let live = true;
    const ask = async () => {
      const found = await commands.mapStates();
      if (!live) return;
      const following = found.status === "ok" ? found.data : null;
      // An unchanged answer keeps the last, so nothing redraws.
      if (!same(following, store.getState().following))
        store.setState({ following });
    };
    void ask();
    const timer = setInterval(ask, POLL);
    return () => {
      live = false;
      clearInterval(timer);
      store.setState({ following: undefined });
    };
  }, [store]);
}
