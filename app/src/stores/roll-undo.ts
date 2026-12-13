import { create } from "zustand";
import type { Settings } from "@/lib/config";
import { scopeOf } from "@/lib/scope";
import type { Patch } from "@/lib/settings";
import { useConfig } from "@/stores/config";
import { draftNow, useRunDrafts } from "@/stores/draft";

/** What one roll changed, to take back. */
export interface RollSnapshot {
  /** The scope's run, or null for Global. */
  run: string | null;
  /** The ids the roll touched, as they were. */
  before: Patch;
  /** The settings the roll made: Undo holds only while the draft still
   * is these. */
  after: Settings;
}

interface RollUndo {
  snapshot: RollSnapshot | null;
  /** The snapshot's run still has the roll's settings. Worked out once as
   * the draft changes, so no reader compares the settings itself. */
  back: boolean;
}

/** The last roll, kept until the next change to the draft. */
export const useRollUndo = create<RollUndo>()(() => ({
  snapshot: null,
  back: false,
}));

/** Whether the draft of the snapshot's run still has the roll's settings. */
const holds = (snapshot: RollSnapshot) =>
  sameSettings(snapshot.after, draftNow(scopeOf(snapshot.run)).settings);

/** Keeps `snapshot` as the one roll to undo. */
export const keepRoll = (snapshot: RollSnapshot) =>
  useRollUndo.setState({ snapshot, back: holds(snapshot) });

/** Forgets the roll. */
export const dropRoll = () =>
  useRollUndo.setState({ snapshot: null, back: false });

/** Works out again whether the roll holds, once per change to a draft. */
function settle() {
  const { snapshot, back } = useRollUndo.getState();
  if (!snapshot) return;
  const now = holds(snapshot);
  if (now !== back) useRollUndo.setState({ back: now });
}

useConfig.subscribePath("config.settings", settle);
useRunDrafts.subscribe(settle);

/** Whether two settings hold the same values. */
export const sameSettings = (a: Settings, b: Settings): boolean => {
  const keys = Object.keys(a);
  return (
    keys.length === Object.keys(b).length &&
    keys.every((k) => k in b && JSON.stringify(a[k]) === JSON.stringify(b[k]))
  );
};

/** The roll to undo in `run`'s draft, while its settings are still the
 * roll's own: any later edit hides it. */
export const undoable = (
  snapshot: RollSnapshot | null,
  run: string | null,
  settings: Settings,
): RollSnapshot | null =>
  snapshot && snapshot.run === run && sameSettings(snapshot.after, settings)
    ? snapshot
    : null;
