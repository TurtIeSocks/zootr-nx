import { ExternalLink } from "lucide-react";
import { useEffect, useMemo } from "react";
import { commands, type Row } from "@/bindings";
import { CheckDetail } from "@/checks/detail";
import { FILTERS, keeps } from "@/checks/rows";
import { InlineError } from "@/components/callout";
import { Help } from "@/components/help";
import { LoadGate } from "@/components/load-gate";
import { NoSeed } from "@/components/no-seed";
import { Button } from "@/components/ui/button";
import { Segmented } from "@/components/ui/segmented";
import { call } from "@/lib/api";
import { useRequestState } from "@/lib/request";
import { ArrowColor } from "@/map/arrow-color";
import { offMap } from "@/map/levels";
import { MapView, OffMap } from "@/map/map-view";
import { useFollow } from "@/map/use-follow";
import { useUnmapped } from "@/map/use-unmapped";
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
  const [all] = useChecks.usePath("rows");
  const [doors] = useChecks.usePath("doors");
  const [picked] = useChecks.usePath("picked");
  const [filter, setFilter] = useUi.usePath("checks.filter");
  const follow = useFollow(state, "off");
  const unmapped = useUnmapped();
  const popOut = useRequestState();
  const rows = useMemo(() => all.filter(keeps(filter)), [all, filter]);
  const pick = (r: Row) => useChecks.setPath("picked", r.spot.hash);
  if (!state || state.id === null) return <NoSeed />;
  return (
    <PanelPage
      barClassName="gap-x-4"
      bar={
        <>
          <Segmented
            options={FILTERS}
            value={filter}
            onValueChange={setFilter}
          />
          <span className="ml-auto flex items-center gap-2">
            <Button
              size="sm"
              variant="secondary"
              disabled={popOut.busy}
              onClick={() => popOut.run(() => call(commands.mapPopOut()))}
            >
              <ExternalLink />
              Pop Out
            </Button>
            <Help topic="map" />
          </span>
        </>
      }
    >
      <InlineError error={error ?? popOut.error} className="px-3 pt-2" />
      <div className="flex min-h-0 flex-1">
        <MapView
          state={state}
          rows={rows}
          all={all}
          doors={doors}
          level={follow.level}
          onLevel={follow.pick}
          picked={picked}
          onPick={pick}
          link={follow.link}
          following={follow.following}
          onMove={follow.moved}
          hidden={unmapped.hidden}
          overlay={
            <>
              {follow.button}
              <ArrowColor />
              {unmapped.button}
            </>
          }
        />
        <OffMap rows={offMap(state, rows)} picked={picked} onPick={pick} />
      </div>
      <CheckDetail />
    </PanelPage>
  );
}
