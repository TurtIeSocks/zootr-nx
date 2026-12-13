import { areas, spots } from "@/routes/dev/areas";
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
  const starred = useUi((s) => s.dev.starred);
  const child = useDev((s) => s.game.state?.child);
  const query = useUi((s) => s.dev.teleport.places);

  return spots(starred, child, query);
}

export function useRecent() {
  const recent = useUi((s) => s.dev.recent.places);
  const starred = useUi((s) => s.dev.starred);
  const child = useDev((s) => s.game.state?.child);
  const query = useUi((s) => s.dev.teleport.places);

  return spots(
    recent.filter((p) => !starred.includes(p)),
    child,
    query,
  ).slice(0, RECENT_PLACES);
}
