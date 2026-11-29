import { useEffect } from "react";
import { CheckDetail } from "@/checks/detail";
import { InlineError } from "@/components/callout";
import { LoadGate } from "@/components/load-gate";
import { NoSeed } from "@/components/no-seed";
import { offMap } from "@/map/levels";
import { MapPanel } from "@/map/map-panel";
import { OffMap } from "@/map/map-view";
import { PanelPage } from "@/shell/page-header";
import { useChecks } from "@/stores/checks";
import { init, useMap } from "@/stores/map";
import { useUi } from "@/stores/ui";

/** The Map tab: the installed seed's checks on the pause map, filtered as
 * the Checks tab is. A pin picks its check, which the detail shows.
 * Follow starts off here, on in the pop out. */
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
  const [picked] = useChecks.usePath("picked");
  const [filter, setFilter] = useUi.usePath("checks.filter");
  if (!state || state.id === null) return <NoSeed />;
  return (
    <PanelPage>
      <InlineError error={error} className="px-3 pt-2" />
      <MapPanel
        state={state}
        filter={filter}
        onFilter={setFilter}
        follow="off"
        popOut
        aside={(rows) => (
          <OffMap
            rows={offMap(state, rows)}
            picked={picked}
            onPick={(r) => useChecks.setPath("picked", r.spot.hash)}
          />
        )}
      />
      <CheckDetail />
    </PanelPage>
  );
}
