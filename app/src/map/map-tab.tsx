import { useEffect } from "react";
import { InlineError } from "@/components/callout";
import { LoadGate } from "@/components/load-gate";
import { NoSeed } from "@/components/no-seed";
import { useMapDev, useMapDevKey } from "@/map/dev-mode";
import { MapPanel } from "@/map/map-panel";
import { PanelPage } from "@/shell/page-header";
import { useChecks } from "@/stores/checks";
import { useDevTools } from "@/stores/config";
import { init, useMap } from "@/stores/map";
import { useUi } from "@/stores/ui";

/** The Map tab: the installed seed's checks on the pause map, filtered as
 * the Checks tab is, with a list of the checks it shows beside it.
 * Follow starts off here, on in the pop out. Dev mode needs no seed. */
export function MapTab() {
  const [loaded] = useMap.usePath("loaded");
  const [checks] = useChecks.usePath("loaded");
  const [error] = useMap.usePath("error");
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
  const [state] = useMap.usePath("state");
  const [error] = useMap.usePath("error");
  const [filter, setFilter] = useUi.usePath("checks.filter");
  const dev = useMapDev();
  // Here, not in the panel, so it works before a seed is installed too.
  useMapDevKey(useDevTools());
  if (!state || (state.id === null && !dev)) return <NoSeed />;
  return (
    <PanelPage>
      <InlineError error={error} className="px-3 pt-2" />
      <MapPanel
        state={state}
        filter={filter}
        onFilter={setFilter}
        follow="off"
        popOut
        list
      />
    </PanelPage>
  );
}
