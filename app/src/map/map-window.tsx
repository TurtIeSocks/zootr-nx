import { useEffect, useMemo } from "react";
import type { Row } from "@/bindings";
import { CheckDetail } from "@/checks/detail";
import { FILTERS, keeps } from "@/checks/rows";
import { Segmented } from "@/components/ui/segmented";
import { ArrowColor } from "@/map/arrow-color";
import { MapView } from "@/map/map-view";
import { useFollow } from "@/map/use-follow";
import { useUnmapped } from "@/map/use-unmapped";
import { init as initChecks, useChecks } from "@/stores/checks";
import { init as initMap, useMap } from "@/stores/map";
import { init as initSeeds } from "@/stores/seeds";
import { useUi } from "@/stores/ui";

/** The map pop out: the map alone, with its own filter, following Link
 * until a level is picked by hand. A pin's check shows below, as in the
 * Map tab. */
export function MapWindow() {
  const [state] = useMap.usePath("state");
  const [all] = useChecks.usePath("rows");
  const [doors] = useChecks.usePath("doors");
  const [picked] = useChecks.usePath("picked");
  const [filter, setFilter] = useUi.usePath("map.filter");
  const follow = useFollow(state, "following");
  const unmapped = useUnmapped();
  const rows = useMemo(() => all.filter(keeps(filter)), [all, filter]);

  useEffect(() => {
    void initSeeds();
    void initChecks();
    void initMap();
  }, []);

  if (!state) return null;
  return (
    <div className="flex h-screen flex-col bg-surface">
      <MapView
        state={state}
        rows={rows}
        all={all}
        doors={doors}
        level={follow.level}
        onLevel={follow.pick}
        picked={picked}
        onPick={(r: Row) => useChecks.setPath("picked", r.spot.hash)}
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
        extra={
          <Segmented
            options={FILTERS}
            value={filter}
            onValueChange={setFilter}
          />
        }
      />
      <CheckDetail />
    </div>
  );
}
