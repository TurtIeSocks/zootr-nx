import { useEffect } from "react";
import { commands, type Looking } from "@/bindings";
import { usePanelStore } from "@/features/map-view/panel-store";
import { useTurns } from "@/features/map-view/use-turns";
import { same } from "@/lib/api";
import { linkOn } from "@/lib/map/follow";
import { poll } from "@/lib/poll";
import type { Stage } from "./stage";
import { withGame } from "./with-game";

/** How often the map asks how the game's camera looks, in ms. */
const POLL = 50;

/** Props for {@link GameTurns}. */
interface GameTurnsProps {
  stage: Stage;
}

/** Turns the 3D map with the game's camera while the button says to (map in
 * 3D spec, 6), Link in its middle. While the camera can't be read, the last
 * look stays. */
export function GameTurns({ stage }: GameTurnsProps) {
  const store = usePanelStore();
  const turns = useTurns();

  useEffect(() => {
    if (turns === "off") return;
    let live = true;
    const view = withGame(stage, turns === "tilt");
    const ask = async () => {
      const found = await commands.mapCamera();
      if (!live) return;
      if (found.status !== "ok") return;
      const looking = found.data;
      const { state, level, here, looking: was } = store.getState();
      if (!same(looking, was)) store.setState({ looking });
      const look = lookOf(looking);
      // Not on a map that doesn't show him.
      if (look && here && linkOn(state, level, here)) view.to(look);
    };
    const stop = poll(ask, POLL);
    return () => {
      live = false;
      stop();
      view.close();
      store.setState({ looking: null });
    };
  }, [store, stage, turns]);

  return null;
}

/** `looking`'s numbers, none where one couldn't be read. */
function lookOf({ at: [x, y, z], yaw, pitch }: Looking) {
  if (x == null || y == null || z == null || yaw == null || pitch == null)
    return null;
  return { at: [x, y, z] as [number, number, number], yaw, pitch };
}
