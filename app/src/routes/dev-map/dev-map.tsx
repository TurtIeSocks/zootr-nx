import { useEffect } from "react";
import { InlineError } from "@/components/callout";
import { LoadGate } from "@/components/load-gate";
import { PanelPage } from "@/components/page-header";
import { MapPanel } from "@/features/map-view";
import { useMapDevKey } from "@/lib/map/dev-mode";
import { BenchBar } from "@/routes/dev-map/bench-bar";
import { SphereBar } from "@/routes/dev-map/sphere-bar";
import { useBenchKeys } from "@/routes/dev-map/use-bench-keys";
import { useBenchLogic } from "@/routes/dev-map/use-bench-logic";
import { init as initBench, stop as stopBench, useBench } from "@/stores/bench";
import { useDevTools } from "@/stores/config";
import { init as initMap, useMap } from "@/stores/map";

/** The Dev map tab: the bench seed, one shuffled in the app's memory with
 * the draft settings and never installed, on the pause map as the Map tab
 * draws the installed one. It follows the settings and the logic on disk,
 * and a slider walks its playthrough. Link's game never reaches it. */
export function DevMap() {
  const ready = useBench((s) => s.ready);
  // The gate shows an error only while it is still closed.
  const error = useBench((s) => (s.ready ? undefined : s.error));

  useBenchKeys();
  useMapDevKey(useDevTools());
  useBenchLogic();

  useEffect(() => {
    void initMap();
    void initBench();
    return stopBench;
  }, []);

  return (
    <LoadGate loaded={ready} error={error}>
      <Loaded />
    </LoadGate>
  );
}

function Loaded() {
  const state = useMap((s) => s.state);

  if (!state) return null;

  return (
    <PanelPage bar={<BenchBar />}>
      <BenchError />
      <MapPanel state={state} filter="map.filter" follow="off" list bench />
      <SphereBar />
    </PanelPage>
  );
}

/** Why the last shuffle failed, above the map. Subscribes to that. */
function BenchError() {
  const error = useBench((s) => s.error);

  return <InlineError error={error} className="px-3 pt-2" />;
}
