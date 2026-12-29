import { useEffect } from "react";
import { MapPanel } from "@/features/map-view";
import { useMapDevKey } from "@/lib/map/dev-mode";
import { cn } from "@/lib/utils";
import { init as initChecks } from "@/stores/checks";
import { init as initConfig, useDevTools } from "@/stores/config";
import { init as initItems } from "@/stores/items";
import { init as initMap, useMap } from "@/stores/map";
import { init as initSeeds } from "@/stores/seeds";

/** The map pop out: the map alone, with its own filter, following Link
 * until a level is picked by hand. A pin's check shows below, as in the
 * Map tab. `bare`, it's the minimap: no controls, for over the game. */
export function MapWindow({ bare = false }: { bare?: boolean }) {
  const state = useMap((s) => s.state);

  useMapDevKey(useDevTools());

  useEffect(() => {
    // Dev mode's button and key wait on Developer Tools.
    void initConfig();
    void initSeeds();
    void initChecks();
    void initMap();
    // Which dogs Link has found, for their pins.
    void initItems();
  }, []);

  if (!state) return null;

  return (
    <div className={cn("flex h-full flex-col", !bare && "bg-backdrop-surface")}>
      <MapPanel
        state={state}
        filter="map.filter"
        follow="following"
        bare={bare}
      />
    </div>
  );
}
