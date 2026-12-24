import { useEffect } from "react";
import { useDevLogic } from "@/features/map-view";
import { followLogic } from "@/stores/bench";

/** Follows the logic on disk: read again when a file of it changes, when
 * the window gets focus back and on ⌘R, as dev mode does, and the bench
 * reshuffles when it changed. */
export function useBenchLogic() {
  const version = useDevLogic(true).logic?.version;

  useEffect(() => {
    if (version !== undefined) followLogic(version);
  }, [version]);
}
