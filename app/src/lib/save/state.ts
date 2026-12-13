import type { Edit, FlagQuery } from "@/bindings";
import type { SaveTab } from "@/lib/save/tabs";

/** What's pending on one run's save: the slot, its stamp and the edits. */
export interface SaveWork {
  slot: number | null;
  /** When the slot's file was written, as last read. Saving over a file
   * written since is refused. */
  stamp: number | null;
  presets: string[];
  edits: Edit[];
  /** How many things `edits` change, as the last stage counted. */
  changes: number;
}

/** The Save page: the open run's work, its tab and the Flags tab's query,
 * and each other run's work, kept for when it opens again. */
export interface SaveUi extends SaveWork {
  tab: SaveTab;
  flags: FlagQuery;
  /** The run the work above is for, null outside a run. */
  run: string | null;
  /** Every other run's work, by run id ("" outside a run). */
  held: Record<string, SaveWork>;
}

/** No work on a save. */
export const NO_WORK: SaveWork = {
  slot: null,
  stamp: null,
  presets: [],
  edits: [],
  changes: 0,
};

export const SAVE_UI: SaveUi = {
  ...NO_WORK,
  tab: "items",
  flags: { search: "", kinds: [], changed: true, staged: false, open: {} },
  run: null,
  held: {},
};
