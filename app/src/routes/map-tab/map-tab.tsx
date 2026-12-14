import { useEffect } from "react";
import { InlineError } from "@/components/callout";
import { LoadGate } from "@/components/load-gate";
import { NoSeed } from "@/components/no-seed";
import { PanelPage } from "@/components/page-header";
import { MapPanel } from "@/features/map-view";
import { useMapDev, useMapDevKey } from "@/lib/map/dev-mode";
import { useChecks } from "@/stores/checks";
import { useDevTools } from "@/stores/config";
import { init, useMap } from "@/stores/map";

/** The Map tab: the installed seed's checks on the pause map, filtered as
 * the Checks tab is, with a list of the checks it shows beside it.
 * Follow starts off here, on in the pop out. Dev mode needs no seed. */
export function MapTab() {
  const loaded = useMap((s) => s.loaded);
  const checks = useChecks((s) => s.loaded);
  // The gate shows an error only while it is still closed.
  const error = useMap((s) => (s.loaded && checks ? undefined : s.error));

  useEffect(() => {
    void init();
  }, []);

  return (
    <LoadGate loaded={loaded && checks} error={error}>
      <Loaded />
    </LoadGate>
  );
}

function Loaded() {
  const state = useMap((s) => s.state);

  const dev = useMapDev();
  // Here, not in the panel, so it works before a seed is installed too.
  useMapDevKey(useDevTools());

  if (!state || (state.id === null && !dev)) return <NoSeed />;

  return (
    <PanelPage>
      <MapError />
      <MapPanel state={state} filter="checks.filter" follow="off" popOut list />
    </PanelPage>
  );
}

/** The map's error, if any, above the panel. Subscribes to the error. */
function MapError() {
  const error = useMap((s) => s.error);

  return <InlineError error={error} className="px-3 pt-2" />;
}
