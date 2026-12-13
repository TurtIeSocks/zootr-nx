import { create } from "zustand";

/** Which of the Checks list's sections are folded, by section key: only
 * those that differ from their default, so a new default reaches every
 * section left alone. */
export type Folds = Record<string, boolean>;

/** A section that folds: its key, and whether it starts folded. */
export interface Foldable {
  key: string;
  byDefault: boolean;
}

/** Whether `section` is folded in `folds`. */
export const isFolded = (folds: Folds, section: Foldable): boolean =>
  folds[section.key] ?? section.byDefault;

/** `folds` with each of `sections` set to `to`: one section for a click,
 * every area for an Option-click. */
export function folded(folds: Folds, sections: Foldable[], to: boolean): Folds {
  const next = { ...folds };
  for (const s of sections) {
    if (to === s.byDefault) delete next[s.key];
    else next[s.key] = to;
  }
  return next;
}

/** The areas folded while a search is typed: all open to start, and
 * dropped when the search clears. */
export const useSearchFolds = create<{ folds: Folds }>(() => ({ folds: {} }));
