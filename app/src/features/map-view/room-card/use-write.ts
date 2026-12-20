import { useCallback } from "react";
import { usePanelStore } from "@/features/map-view/panel-store";
import { useRun } from "@/lib/request";

/** Runs a write in the card's request, then reads the logic again. */
export function useWrite() {
  const run = useRun();
  const store = usePanelStore();

  return useCallback(
    (write: () => Promise<unknown>) =>
      run(async () => {
        await write();
        store.getState().dev.reload?.();
      }),
    [run, store],
  );
}
