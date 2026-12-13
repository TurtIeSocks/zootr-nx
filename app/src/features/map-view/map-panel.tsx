import { ExternalLink, Radar } from "lucide-react";
import { useCallback, useLayoutEffect, useRef, useState } from "react";
import { commands, type MapState, type Row, type Stone } from "@/bindings";
import { InlineError } from "@/components/callout";
import { Button } from "@/components/ui/button";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { CheckCard } from "@/features/map-view/check-card";
import { FollowButton } from "@/features/map-view/follow-controls";
import { LogicBanner } from "@/features/map-view/logic-banner";
import { MapDevButton } from "@/features/map-view/map-dev-button";
import { MapLayers } from "@/features/map-view/map-layers";
import { MapList } from "@/features/map-view/map-list";
import { MapSettings } from "@/features/map-view/map-settings";
import { MapView } from "@/features/map-view/map-view";
import {
  createPanel,
  type FilterPath,
  PanelContext,
  usePanel,
  usePanelStore,
} from "@/features/map-view/panel-store";
import { PanelSync } from "@/features/map-view/panel-sync";
import { StoneCard } from "@/features/map-view/stone-card";
import { useCard } from "@/features/map-view/use-card";
import { step } from "@/features/map-view/use-follow";
import { useMinimapDrawer } from "@/features/map-view/use-minimap-drawer";
import { useArranging } from "@/features/window-frame";
import { call } from "@/lib/api";
import { stoneKey, stoneOf } from "@/lib/checks/stones";
import type { Mode } from "@/lib/map/follow";
import type { Level } from "@/lib/map/levels";
import { useRequest } from "@/lib/request";
import { RequestProvider } from "@/lib/request-provider";
import { useChecks } from "@/stores/checks";
import { useDevTools } from "@/stores/config";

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
}: MapPanelProps) {
  const [store] = useState(() =>
    createPanel({ state, filter, mode, popOut, list, bare }),
  );
  useLayoutEffect(() => {
    store.setState({ filter, mode, popOut, list, bare });
  }, [store, filter, mode, popOut, list, bare]);
  const box = useRef<HTMLDivElement>(null);
  return (
    <PanelContext value={store}>
      <PanelSync state={state} />
      <Synced>
        <RequestProvider>
          {!bare && <PanelErrors />}
          <div ref={box} className="flex min-h-0 flex-1">
            <PanelMap
              corner={bare ? undefined : <PanelCorner />}
              follow={bare ? undefined : <FollowButton />}
            />
            {list && <MapList />}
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
  const error = usePanel((s) => s.error);
  return (
    <>
      <InlineError error={error} className="px-3 pt-2" />
      <LogicBanner className="px-3 pt-2" />
    </>
  );
}

/** Props for {@link PanelMap}. */
interface PanelMapProps {
  corner?: React.ReactNode;
  follow?: React.ReactNode;
}

/** The map itself, from the map's store. The one part that redraws when
 * the pins change; each pin that didn't change skips its redraw. */
function PanelMap({ corner, follow }: PanelMapProps) {
  const { hoverRow, hoverStone } = usePanelStore().getState();
  const state = usePanel((s) => s.state);
  const rows = usePanel((s) => s.rows);
  const layered = usePanel((s) => s.layered);
  const doors = usePanel((s) => s.doors);
  const level = usePanel((s) => s.level);
  const hidden = usePanel((s) => s.hidden);
  const bare = usePanel((s) => s.bare);
  const mode = usePanel((s) => s.mode);
  const picked = useChecks((s) => s.picked);
  const stones = useChecks((s) => s.stones);
  const onLevel = useCallback(
    (level: Level) => step(mode, { type: "pick", level }),
    [mode],
  );
  const onMove = useCallback(() => step(mode, { type: "moved" }), [mode]);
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
      keep={bare ? "minimap" : "map"}
      clock
      follow={follow}
      ages={!bare}
      corner={corner}
    />
  );
}

/** The controls over the map's top right corner. */
function PanelCorner() {
  const popOut = usePanel((s) => s.popOut);
  const devTools = useDevTools();
  return (
    <>
      {popOut && <PopOutButtons />}
      <MapSettings />
      <MapLayers />
      {devTools && <MapDevButton />}
    </>
  );
}

/** Pops the map out, or the minimap over the game. */
function PopOutButtons() {
  const popping = useRequest();
  return (
    <>
      <Tooltip>
        <TooltipTrigger asChild>
          <Button
            size="icon-sm"
            variant="secondary"
            className="shadow-md"
            aria-label="Pop out"
            disabled={popping.busy}
            onClick={() => popping.run(() => call(commands.mapPopOut()))}
          >
            <ExternalLink />
          </Button>
        </TooltipTrigger>
        <TooltipContent side="left">Pop the map out</TooltipContent>
      </Tooltip>
      <Tooltip>
        <TooltipTrigger asChild>
          <Button
            size="icon-sm"
            variant="secondary"
            className="shadow-md"
            aria-label="Minimap"
            disabled={popping.busy}
            onClick={() => popping.run(() => call(commands.minimapPopOut()))}
          >
            <Radar />
          </Button>
        </TooltipTrigger>
        <TooltipContent side="left">
          A minimap over the game, in place of its own
        </TooltipContent>
      </Tooltip>
    </>
  );
}

/** The picked check's or stone's card, and the hovered one's, each beside
 * its mark. On the minimap the card opens in its drawer, beside it: here
 * it would be clipped by the map and cover it. */
function PanelCards({ box }: { box: React.RefObject<HTMLElement | null> }) {
  // What the marks are drawn from: when it changes, the marks the cards
  // sit beside may have gone, so `useCard` looks for them again.
  usePanel((s) => s.rows);
  usePanel((s) => s.level);
  usePanel((s) => s.hidden);
  const bare = usePanel((s) => s.bare);
  const all = usePanel((s) => s.all);
  const stones = useChecks((s) => s.stones);
  const card = useCard(box);
  // Not while the minimap's being arranged.
  const arranging = useArranging();
  const drawn = card.hovered.hash ?? card.picked.hash;
  useMinimapDrawer(bare, arranging ? null : drawn, () => {
    card.unpick();
    card.unhover();
  });
  if (bare) return null;
  const rowOf = (hash: string | null) => all.find((r) => r.spot.hash === hash);
  const stoneAt = (key: string | null) =>
    stones.find((s) => s.name === stoneOf(key));
  const { picked, hovered } = card;
  return (
    <>
      <CheckCard
        row={rowOf(picked.hash)}
        anchor={picked.anchor}
        pinned
        onClose={card.unpick}
      />
      <CheckCard
        row={rowOf(hovered.hash)}
        anchor={hovered.anchor}
        pinned={false}
        onClose={card.unhover}
        onEnter={card.stay}
        onLeave={card.leave}
      />
      <StoneCard
        stone={stoneAt(picked.hash)}
        anchor={picked.anchor}
        onClose={card.unpick}
      />
      <StoneCard
        stone={stoneAt(hovered.hash)}
        anchor={hovered.anchor}
        onClose={card.unhover}
        onEnter={card.stay}
        onLeave={card.leave}
      />
    </>
  );
}
