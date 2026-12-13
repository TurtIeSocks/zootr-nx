import { useMemo } from "react";
import { areas, spots } from "@/dev/areas";
import { RECENT_PLACES } from "@/dev/requests";
import { useDev } from "@/stores/dev";
import { useUi } from "@/stores/ui";

/** What the places list shows for the current search: the starred spots,
 * the recent ones and the areas, built from the options, Link's age and
 * map, the stars, the recents and the search text. */
export function usePlaces() {
  const places = useDev((s) => s.options.places);
  const child = useDev((s) => s.game.state?.child);
  const map = useDev((s) => s.game.state?.map);
  const starred = useUi((s) => s.dev.starred);
  const recent = useUi((s) => s.dev.recent.places);
  const query = useUi((s) => s.dev.teleport.places);
  const shown = useMemo(
    () => areas(places, child, query, map),
    [places, child, query, map],
  );
  const stars = useMemo(
    () => spots(starred, child, query),
    [starred, child, query],
  );
  // Starred places leave Recent, which still shows its five.
  const lately = useMemo(
    () =>
      spots(
        recent.filter((p) => !starred.includes(p)),
        child,
        query,
      ).slice(0, RECENT_PLACES),
    [recent, starred, child, query],
  );

  return useMemo(() => ({ stars, lately, shown }), [stars, lately, shown]);
}
