import { useEffect } from "react";
import { usePanel } from "@/features/map-view/panel-store";
import { useDevTools } from "@/stores/config";
import { feed, init, useMeasure } from "@/stores/measure";

/** Keeps the measuring tool on the map, with Developer Tools on: the
 * measurement every window shares, and where Link is. Shows nothing. */
export function RulerFeed() {
  const devTools = useDevTools();

  const bare = usePanel((s) => s.bare);

  if (!devTools || bare) return null;

  return <WhereLinkIs />;
}

/** Hands the map's own read of Link to the measuring tool. */
function WhereLinkIs() {
  const here = usePanel((s) => s.here);

  useEffect(() => {
    init().catch((e) => useMeasure.setPath("error", String(e)));
    return () => feed(null);
  }, []);
  useEffect(() => {
    if (!here) return feed(null);
    const { map, child, at, floor, room } = here;
    feed({ map, child, at, floor, room });
  }, [here]);

  return null;
}
