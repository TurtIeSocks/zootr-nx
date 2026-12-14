import { useCallback, useEffect, useMemo } from "react";
import type { Fold } from "@/features/check-info";
import {
  type Foldable,
  type Folds,
  folded,
  isFolded,
  useSearchFolds,
} from "@/lib/checks/folds";
import type { Item, Section } from "@/routes/checks/sections";
import { useUi } from "@/stores/ui";

/** A section as the list shows it: its rows gone while folded, and its
 * fold to offer. */
export interface Shown {
  section: Section;
  items: Item[];
  fold?: Fold;
}

/** `sections` folded by the kept folds, each heading able to change
 * them. While a search is typed, areas fold by the search's own folds
 * (see {@link foldsOf}), all open to start. */
export function useFolded(sections: Section[]): Shown[] {
  const folds = useFolds();

  return useMemo(() => {
    const areaSections = sections.filter((s) => s.area);
    return sections.map((section) => {
      const shut = isFolded(folds(section), section);
      const onFold = (every: boolean) =>
        setFolds(every && section.area ? areaSections : [section], !shut);
      return {
        section,
        items: shut ? [] : section.items,
        fold: { folded: shut, onFold },
      };
    });
  }, [sections, folds]);
}

/** A section's key and default fold, and whether it's an area. */
type FoldsIn = Foldable & { area: boolean };

/** Which folds `section` goes by: the kept folds, or while a search is
 * typed the search's own for areas, so a fold made to look through
 * matches never hides an area once the search clears. */
const foldsOf = (
  section: FoldsIn,
  searching: boolean,
  kept: Folds,
  searched: Folds,
) => (searching && section.area ? searched : kept);

/** Every section's folds, read as the list draws: by the kept folds, or
 * while a search is typed the search's own for areas. */
function useFolds() {
  const kept = useUi((s) => s.checks.folds);
  const query = useUi((s) => s.checks.query);

  const searching = query.trim() !== "";

  const searched = useSearchFolds((s) => s.folds);

  useEffect(() => {
    if (!searching) useSearchFolds.setState({ folds: {} });
  }, [searching]);

  return useCallback(
    (s: FoldsIn) => foldsOf(s, searching, kept, searched),
    [kept, searching, searched],
  );
}

/** Sets each of `sections` to fold `to` in whichever folds it goes by.
 * Reads the stores as it's called: a click needs no subscription. */
export function setFolds(sections: FoldsIn[], to: boolean) {
  const searching = useUi.getPath("checks.query").trim() !== "";
  const kept = useUi.getPath("checks.folds");
  const searched = useSearchFolds.getState().folds;
  // In a search every area starts open, whatever it keeps.
  const open = (s: FoldsIn) => ({ ...s, byDefault: false });
  const inSearch = (s: FoldsIn) => searching && s.area;
  const shown = sections.filter(inSearch).map(open);
  if (shown.length)
    useSearchFolds.setState({ folds: folded(searched, shown, to) });
  const rest = sections.filter((s) => !inSearch(s));
  if (rest.length) useUi.setPath("checks.folds", folded(kept, rest, to));
}
