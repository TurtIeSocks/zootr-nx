import { useCallback, useLayoutEffect, useRef, useState } from "react";
import type { MapState, Row, Stone } from "@/bindings";
import { InlineError } from "@/components/callout";
import { FollowButton } from "@/features/map-view/follow-button";
import { LogicBanner } from "@/features/map-view/logic-banner";
import { MapList } from "@/features/map-view/map-list";
import { MapTools } from "@/features/map-view/map-tools";
import { MapView } from "@/features/map-view/map-view";
import { PanelCards } from "@/features/map-view/panel-cards";
import { PanelCorner } from "@/features/map-view/panel-corner";
import { PanelSide } from "@/features/map-view/panel-side";
import {
  createPanel,
  type FilterPath,
  PanelContext,
  usePanel,
  usePanelStore,
} from "@/features/map-view/panel-store";
import { PanelSync } from "@/features/map-view/panel-sync";
import { RulerFeed } from "@/features/map-view/ruler-feed";
import { step } from "@/features/map-view/use-follow";
import { stoneKey } from "@/lib/checks/stones";
import type { Mode } from "@/lib/map/follow";
import type { Level } from "@/lib/map/levels";
import { RequestProvider } from "@/lib/request-provider";
import { useChecks } from "@/stores/checks";

/** Picks a check, or a gossip stone, as the Checks tab does. */
const pickRow = (r: Row) => useChecks.setPath("picked", r.spot.hash);
const pickStone = (s: Stone) => useChecks.setPath("picked", stoneKey(s.name));

/** Props for {@link MapPanel}. */
interface MapPanelProps {
  state: MapState;
  /** Which filter in the view state says which checks get pins. */
  filter: FilterPath;
  /** Follow's mode to start in. */
  follow: Mode;
  /** Offers to pop the map out: not in the pop out itself. */
  popOut?: boolean;
  /** Lists the checks the map shows beside it. */
  list?: boolean;
  /** The minimap: the map with only its level, floor and zoom controls,
   * following Link at his age (back to him whenever he moves). */
  bare?: boolean;
  /** The Dev map's bench seed, at the slider's step, with what each check
   * holds. */
  bench?: boolean;
}

/** The map with every control over it, as the Map tab and the pop out
 * both show it. Hovering a pin shows its check in a card, and a click
 * keeps the card open. It reads nothing itself: {@link PanelSync} works
 * out what's drawn into the map's own store, and each part below reads
 * only what it shows from there, so a change redraws only those parts. */
export function MapPanel({
  state,
  filter,
  follow: mode,
  popOut = false,
  list = false,
  bare = false,
  bench = false,
}: MapPanelProps) {
  const box = useRef<HTMLDivElement>(null);

  const [store] = useState(() =>
    createPanel({ state, filter, mode, popOut, list, bare, bench }),
  );

  useLayoutEffect(() => {
    store.setState({ filter, mode, popOut, list, bare, bench });
  }, [store, filter, mode, popOut, list, bare, bench]);

  return (
    <PanelContext value={store}>
      <PanelSync state={state} />
      <RulerFeed />
      <Synced>
        <RequestProvider>
          {!bare && <PanelErrors />}
          <div ref={box} className="flex min-h-0 flex-1">
            <PanelMap
              corner={bare ? undefined : <PanelCorner />}
              tools={bare ? undefined : <MapTools />}
              follow={bare ? undefined : <FollowButton />}
            />
            <PanelSide>{list && <MapList />}</PanelSide>
          </div>
        </RequestProvider>
        <PanelCards box={box} />
      </Synced>
    </PanelContext>
  );
}

/** Its children, once {@link PanelSync} has worked out what's drawn: a
 * layout effect, so before the first paint. */
function Synced({ children }: { children: React.ReactNode }) {
  return usePanel((s) => s.synced) ? children : null;
}

/** Why dev mode couldn't draw what it meant to, and dev mode's word that a
 * logic file doesn't load. */
function PanelErrors() {
  return (
    <>
      <DevError />
      <LogicBanner className="px-3 pt-2" />
    </>
  );
}

/** Why dev mode couldn't draw what it meant to. It subscribes to that. */
function DevError() {
  const error = usePanel((s) => s.error);

  return <InlineError error={error} className="px-3 pt-2" />;
}

/** Props for {@link PanelMap}. */
interface PanelMapProps {
  corner?: React.ReactNode;
  tools?: React.ReactNode;
  follow?: React.ReactNode;
}

/** The map itself, from the map's store. The one part that redraws when
 * the pins change; each pin that didn't change skips its redraw. */
function PanelMap({ corner, tools, follow }: PanelMapProps) {
  const picked = useChecks((s) => s.picked);
  const stones = useChecks((s) => s.stones);

  const store = usePanelStore();
  const state = usePanel((s) => s.state);
  const rows = usePanel((s) => s.rows);
  const layered = usePanel((s) => s.layered);
  const doors = usePanel((s) => s.doors);
  const level = usePanel((s) => s.level);
  const hidden = usePanel((s) => s.hidden);
  const bare = usePanel((s) => s.bare);
  const bench = usePanel((s) => s.bench);

  const { hoverRow, hoverStone } = store.getState();

  const onLevel = useCallback(
    (level: Level) => step(store.getState().mode, { type: "pick", level }),
    [store],
  );
  const onMove = useCallback(
    () => step(store.getState().mode, { type: "moved" }),
    [store],
  );

  return (
    <MapView
      state={state}
      rows={rows}
      all={layered}
      doors={doors}
      level={level}
      onLevel={onLevel}
      picked={picked}
      onPick={pickRow}
      onHover={hoverRow}
      stones={stones}
      onPickStone={pickStone}
      onHoverStone={hoverStone}
      onMove={onMove}
      hidden={hidden}
      art={bench || undefined}
      place="panel"
      keep={bare ? "minimap" : "map"}
      clock
      follow={follow}
      ages={!bare}
      corner={corner}
      tools={tools}
    />
  );
}
