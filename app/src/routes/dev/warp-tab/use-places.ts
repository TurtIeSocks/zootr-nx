import { areas, named, spots } from "@/routes/dev/areas";
import { RECENT_PLACES } from "@/routes/dev/requests";
import { useDev } from "@/stores/dev";
import { useUi } from "@/stores/ui";

export function useShown() {
  const places = useDev((s) => s.options.places);
  const child = useDev((s) => s.game.state?.child);
  const query = useUi((s) => s.dev.teleport.places);
  const map = useDev((s) => s.game.state?.map);

  return areas(places, child, query, map);
}

export function useStarred() {
  const places = useDev((s) => s.options.places);
  const starred = useUi((s) => s.dev.starred);
  const child = useDev((s) => s.game.state?.child);
  const query = useUi((s) => s.dev.teleport.places);

  return spots(named(starred, places), child, query);
}

export function useRecent() {
  const places = useDev((s) => s.options.places);
  const recent = useUi((s) => s.dev.recent.places);
  const starred = useUi((s) => s.dev.starred);
  const child = useDev((s) => s.game.state?.child);
  const query = useUi((s) => s.dev.teleport.places);

  return spots(
    named(
      recent.filter((p) => !starred.includes(p)),
      places,
    ),
    child,
    query,
  ).slice(0, RECENT_PLACES);
}
