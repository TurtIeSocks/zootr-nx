import { useEffect } from "react";
import { cn } from "@/lib/utils";
import { useMapDevKey } from "@/map/dev-mode";
import { MapPanel } from "@/map/map-panel";
import { init as initChecks } from "@/stores/checks";
import { init as initConfig, useDevTools } from "@/stores/config";
import { init as initMap, useMap } from "@/stores/map";
import { init as initSeeds } from "@/stores/seeds";
import { useUi } from "@/stores/ui";

/** The map pop out: the map alone, with its own filter, following Link
 * until a level is picked by hand. A pin's check shows below, as in the
 * Map tab. `bare`, it's the minimap: no controls, for over the game. */
export function MapWindow({ bare = false }: { bare?: boolean }) {
  const [state] = useMap.usePath("state");
  const [filter, setFilter] = useUi.usePath("map.filter");
  useMapDevKey(useDevTools());

  useEffect(() => {
    // Dev mode's button and key wait on Developer Tools.
    void initConfig();
    void initSeeds();
    void initChecks();
    void initMap();
  }, []);

  if (!state) return null;
  return (
    <div className={cn("flex h-full flex-col", !bare && "bg-backdrop-surface")}>
      <MapPanel
        state={state}
        filter={filter}
        onFilter={setFilter}
        follow="following"
        bare={bare}
      />
    </div>
  );
}
