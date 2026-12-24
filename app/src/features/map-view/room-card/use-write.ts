import { useCallback } from "react";
import { dropMapPick } from "@/features/map-view/map-pick";
import { usePanelStore } from "@/features/map-view/panel-store";
import { useRun } from "@/lib/request";

/** Runs a write in the card's request, then reads the logic again. A click
 * the card asked of the map is dropped: what it would write is what the
 * card said before this. */
export function useWrite() {
  const run = useRun();
  const store = usePanelStore();

  return useCallback(
    (write: () => Promise<unknown>) => {
      dropMapPick();
      return run(async () => {
        await write();
        store.getState().dev.reload?.();
      });
    },
    [run, store],
  );
}
