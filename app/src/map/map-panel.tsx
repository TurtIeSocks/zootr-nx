import { ExternalLink } from "lucide-react";
import { type ReactNode, useMemo } from "react";
import { commands, type MapState, type Row } from "@/bindings";
import { type Filter, keeps } from "@/checks/rows";
import { InlineError } from "@/components/callout";
import { Button } from "@/components/ui/button";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { call } from "@/lib/api";
import { useRequestState } from "@/lib/request";
import type { Mode } from "@/map/follow";
import { forAge } from "@/map/levels";
import { MapSettings } from "@/map/map-settings";
import { MapView } from "@/map/map-view";
import { useFollow } from "@/map/use-follow";
import { useReveal } from "@/map/use-reveal";
import { useChecks } from "@/stores/checks";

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
  /** Beside the map, given the rows the filter keeps. */
  aside?: (rows: Row[]) => ReactNode;
}

/** The map with every control over it, as the Map tab and the pop out
 * both show it. A pin picks its check. */
export function MapPanel({
  state,
  filter,
  onFilter,
  follow: mode,
  popOut,
  aside,
}: MapPanelProps) {
  const [all] = useChecks.usePath("rows");
  const [doors] = useChecks.usePath("doors");
  const [picked] = useChecks.usePath("picked");
  const follow = useFollow(state, mode);
  const reveal = useReveal(state);
  const popping = useRequestState();
  // The age picked leaves out the checks only the other age can get.
  const age = follow.level.age;
  const aged = useMemo(() => all.filter(forAge(age)), [all, age]);
  const rows = useMemo(() => aged.filter(keeps(filter)), [aged, filter]);
  return (
    <>
      <InlineError error={popping.error} className="px-3 pt-2" />
      <div className="flex min-h-0 flex-1">
        <MapView
          state={state}
          rows={rows}
          all={aged}
          doors={doors}
          level={follow.level}
          onLevel={follow.pick}
          picked={picked}
          onPick={(r: Row) => useChecks.setPath("picked", r.spot.hash)}
          link={follow.link}
          following={follow.following}
          onMove={follow.moved}
          hidden={reveal.hidden}
          follow={follow.button}
          corner={
            <>
              {popOut && (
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
                  <TooltipContent side="left">Pop the map out</TooltipContent>
                </Tooltip>
              )}
              <MapSettings
                filter={filter}
                onFilter={onFilter}
                lost={reveal.lost}
              />
            </>
          }
        />
        {aside?.(rows)}
      </div>
    </>
  );
}
