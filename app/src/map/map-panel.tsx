import { ExternalLink, Radar } from "lucide-react";
import { useMemo, useRef } from "react";
import { commands, type MapState, type Row, type Stone } from "@/bindings";
import { type Filter, keeps } from "@/checks/rows";
import { stoneKey, stoneOf } from "@/checks/stones";
import { InlineError } from "@/components/callout";
import { Button } from "@/components/ui/button";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { call } from "@/lib/api";
import { useRequestState } from "@/lib/request";
import { CheckCard } from "@/map/check-card";
import { matcher } from "@/map/check-query";
import { DevContext } from "@/map/dev-view";
import type { Mode } from "@/map/follow";
import { forAge, offMap, rowsOn } from "@/map/levels";
import { LogicBanner } from "@/map/logic-banner";
import { MapDevButton } from "@/map/map-dev-button";
import { MapLayers } from "@/map/map-layers";
import { MapList } from "@/map/map-list";
import { MapSettings } from "@/map/map-settings";
import { MapView } from "@/map/map-view";
import { StoneCard } from "@/map/stone-card";
import { useCard } from "@/map/use-card";
import { useClock } from "@/map/use-clock";
import { useDevMap } from "@/map/use-dev-map";
import { useFollow } from "@/map/use-follow";
import { useMinimapDrawer } from "@/map/use-minimap-drawer";
import { useReveal } from "@/map/use-reveal";
import { useArranging } from "@/pop-out/overlay";
import { useChecks } from "@/stores/checks";
import { useDevTools } from "@/stores/config";
import { useUi } from "@/stores/ui";

/** No card beside a mark: the minimap's open in its drawer. */
const NOWHERE = {
  picked: { hash: null, anchor: null },
  hovered: { hash: null, anchor: null },
} as const;

/** Props for {@link MapPanel}. */
interface MapPanelProps {
  state: MapState;
  /** Which checks get pins. */
  filter: Filter;
  onFilter: (filter: Filter) => void;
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
 * keeps the card open. */
export function MapPanel({
  state: seeded,
  filter,
  onFilter,
  follow: mode,
  popOut,
  list,
  bare,
}: MapPanelProps) {
  const devTools = useDevTools();
  const { state, all, doors, view, error } = useDevMap(seeded);
  const [stones] = useChecks.usePath("stones");
  const [hidden] = useUi.usePath("mapHiddenKinds");
  const [query] = useUi.usePath("map.query");
  const follow = useFollow(state, mode, bare);
  const clock = useClock();
  const reveal = useReveal(state, view.on);
  const popping = useRequestState();
  const box = useRef<HTMLDivElement>(null);
  const card = useCard(box, undefined, view.warping?.busy);
  const pick = (r: Row) => useChecks.setPath("picked", r.spot.hash);
  const picked = card.picked.hash;
  const rowOf = (hash: string | null) => all.find((r) => r.spot.hash === hash);
  const hover = (r: Row | null) => (r ? card.enter(r.spot.hash) : card.leave());
  const pickStone = (s: Stone) => useChecks.setPath("picked", stoneKey(s.name));
  const hoverStone = (s: Stone | null) =>
    s ? card.enter(stoneKey(s.name)) : card.leave();
  const stoneAt = (key: string | null) =>
    stones.find((s) => s.name === stoneOf(key));
  // On the minimap a card opens in its drawer, beside it: here it would
  // be clipped by the map and cover it. Not while it's being arranged.
  const arranging = useArranging();
  const drawn = card.hovered.hash ?? card.picked.hash;
  useMinimapDrawer(!!bare, arranging ? null : drawn, () => {
    card.unpick();
    card.unhover();
  });
  // Elsewhere it sits beside its mark.
  const beside = bare ? NOWHERE : card;
  // The age picked leaves out the checks only the other age can get.
  const age = follow.level.age;
  const aged = useMemo(() => all.filter(forAge(age)), [all, age]);
  // A kind's layer is off, or the list's search leaves a check out: it
  // gets no pin, no list row, and no share of an area's badge. A check
  // from a seed that kept no kind has no layer to lose. Without the list
  // there's no search to see, so none applies.
  const layered = useMemo(() => {
    const searched = matcher(list ? query : "", view);
    return aged.filter(
      (r) => (!r.spot.kind || !hidden.includes(r.spot.kind)) && searched(r),
    );
  }, [aged, hidden, list, query, view]);
  const rows = useMemo(
    () => (view.on ? layered : layered.filter(keeps(filter))),
    [layered, filter, view.on],
  );
  return (
    <DevContext value={view}>
      {!bare && (
        <>
          <InlineError error={popping.error ?? error} className="px-3 pt-2" />
          <LogicBanner className="px-3 pt-2" />
        </>
      )}
      <div ref={box} className="flex min-h-0 flex-1">
        <MapView
          state={state}
          rows={rows}
          all={layered}
          doors={doors}
          level={follow.level}
          onLevel={follow.pick}
          picked={picked}
          onPick={pick}
          onHover={hover}
          stones={stones}
          onPickStone={pickStone}
          onHoverStone={hoverStone}
          link={follow.link}
          following={follow.following}
          onMove={follow.moved}
          hidden={reveal.hidden}
          keep={bare ? "minimap" : "map"}
          clock={clock}
          follow={bare ? undefined : follow.button}
          ages={!bare}
          corner={
            !bare && (
              <>
                {popOut && (
                  <>
                    <Tooltip>
                      <TooltipTrigger asChild>
                        <Button
                          size="icon-sm"
                          variant="secondary"
                          className="shadow-md"
                          aria-label="Pop out"
                          disabled={popping.busy}
                          onClick={() =>
                            popping.run(() => call(commands.mapPopOut()))
                          }
                        >
                          <ExternalLink />
                        </Button>
                      </TooltipTrigger>
                      <TooltipContent side="left">
                        Pop the map out
                      </TooltipContent>
                    </Tooltip>
                    <Tooltip>
                      <TooltipTrigger asChild>
                        <Button
                          size="icon-sm"
                          variant="secondary"
                          className="shadow-md"
                          aria-label="Minimap"
                          disabled={popping.busy}
                          onClick={() =>
                            popping.run(() => call(commands.minimapPopOut()))
                          }
                        >
                          <Radar />
                        </Button>
                      </TooltipTrigger>
                      <TooltipContent side="left">
                        A minimap over the game, in place of its own
                      </TooltipContent>
                    </Tooltip>
                  </>
                )}
                <MapSettings
                  filter={filter}
                  onFilter={onFilter}
                  lost={reveal.lost}
                  dev={view.on}
                />
                <MapLayers />
                {devTools && <MapDevButton />}
              </>
            )
          }
        />
        {list && (
          <MapList
            here={rowsOn(state, follow.level, rows, reveal.hidden)}
            off={offMap(state, rows)}
            picked={picked}
            onPick={pick}
            onHover={hover}
          />
        )}
      </div>
      <CheckCard
        row={rowOf(beside.picked.hash)}
        anchor={beside.picked.anchor}
        pinned
        onClose={card.unpick}
      />
      <CheckCard
        row={rowOf(beside.hovered.hash)}
        anchor={beside.hovered.anchor}
        pinned={false}
        onClose={card.unhover}
        onEnter={card.stay}
        onLeave={card.leave}
      />
      <StoneCard
        stone={stoneAt(beside.picked.hash)}
        anchor={beside.picked.anchor}
        onClose={card.unpick}
      />
      <StoneCard
        stone={stoneAt(beside.hovered.hash)}
        anchor={beside.hovered.anchor}
        onClose={card.unhover}
        onEnter={card.stay}
        onLeave={card.leave}
      />
    </DevContext>
  );
}
