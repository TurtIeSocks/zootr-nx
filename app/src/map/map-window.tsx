import { useEffect, useMemo, useReducer, useState } from "react";
import { commands, type Row } from "@/bindings";
import { FILTERS, keeps, nameOf, statusLabel } from "@/checks/rows";
import { Button } from "@/components/ui/button";
import { Segmented } from "@/components/ui/segmented";
import { follow, levelOf } from "@/map/follow";
import { statusOf, WORLD } from "@/map/levels";
import { MapView } from "@/map/map-view";
import { init as initChecks, useChecks } from "@/stores/checks";
import { init as initMap, useMap } from "@/stores/map";
import { init as initSeeds } from "@/stores/seeds";
import { useUi } from "@/stores/ui";

/** How often Follow asks where Link is, in ms. */
const POLL = 1000;

/** The map pop out: the map alone, with its own filter, following Link
 * until a level is picked by hand. */
export function MapWindow() {
  const [state] = useMap.usePath("state");
  const [all] = useChecks.usePath("rows");
  const [doors] = useChecks.usePath("doors");
  const [filter, setFilter] = useUi.usePath("map.filter");
  const [view, dispatch] = useReducer(follow, {
    following: true,
    level: WORLD,
  });
  const [game, setGame] = useState(true);
  const [picked, setPicked] = useState<Row | null>(null);
  const rows = useMemo(() => all.filter(keeps(filter)), [all, filter]);

  useEffect(() => {
    void initSeeds();
    void initChecks();
    void initMap();
  }, []);

  useEffect(() => {
    if (!view.following || !state) return;
    let live = true;
    const ask = async () => {
      const here = await commands.mapHere();
      if (!live) return;
      setGame(here.status === "ok");
      if (here.status === "ok")
        dispatch({ type: "seen", level: levelOf(state, here.data) });
    };
    void ask();
    const timer = setInterval(ask, POLL);
    return () => {
      live = false;
      clearInterval(timer);
    };
  }, [view.following, state]);

  if (!state) return null;
  const status = picked ? statusLabel(statusOf(picked)) : undefined;
  return (
    <div className="flex h-screen flex-col bg-surface">
      <MapView
        state={state}
        rows={rows}
        all={all}
        doors={doors}
        level={view.level}
        onLevel={(level) => dispatch({ type: "pick", level })}
        picked={picked?.spot.hash ?? null}
        onPick={setPicked}
        extra={
          <>
            <Segmented
              options={FILTERS}
              value={filter}
              onValueChange={setFilter}
            />
            <Button
              size="sm"
              variant={view.following ? "secondary" : "ghost"}
              aria-pressed={view.following}
              onClick={() => dispatch({ type: "follow" })}
            >
              {view.following && !game ? "No game" : "Follow"}
            </Button>
          </>
        }
      />
      {picked && (
        <p className="border-line border-t px-3 py-1.5 text-[13px]">
          {nameOf(picked)}
          {status && <span className="text-ink-muted">, {status}</span>}
        </p>
      )}
    </div>
  );
}
