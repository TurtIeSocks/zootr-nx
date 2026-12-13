import { NO_WORK, type SaveWork } from "@/lib/save/state";
import { useRoute } from "@/stores/route";
import { useUi } from "@/stores/ui";

/** A run's key in `held`: its id, "" outside a run. */
const keyOf = (run: string | null) => run ?? "";

/** Puts the Save page's work aside for the run it was for, and takes up
 * run `run`'s, or none, so a run's pending edits stay with it. */
export function switchSave(run: string | null) {
  const save = useUi.getState().save;
  if (save.run === run) return;
  const { slot, stamp, presets, edits, changes } = save;
  const held: Record<string, SaveWork> = {
    ...save.held,
    [keyOf(save.run)]: { slot, stamp, presets, edits, changes },
  };
  const next = held[keyOf(run)] ?? NO_WORK;
  delete held[keyOf(run)];
  useUi.setPath("save", { ...save, ...next, run, held });
}

/** Whether {@link followSaveRun} has started. */
let following = false;

/** Keeps the Save page's work with the run the main window has open, now
 * and each time it opens another. Once per window. */
export function followSaveRun() {
  if (following) return;
  following = true;
  switchSave(useRoute.getState().run);
  useRoute.subscribe((s) => switchSave(s.run));
}
