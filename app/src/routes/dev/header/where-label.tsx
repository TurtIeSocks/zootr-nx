import { LoaderCircle } from "lucide-react";
import type React from "react";
import { Tip } from "@/components/tip";
import { Badge } from "@/components/ui/badge";
import { cn } from "@/lib/utils";
import { mapName } from "@/routes/dev/areas";
import { useDev } from "@/stores/dev";

const TITLE_CLASS =
  "flex items-center gap-2 font-semibold text-[15px] leading-5";

/** Where Link is, named once: the last warp's spot while he's still on
 * its map, else the area, with the map id in its tip. Then what holds
 * the game up. Or why the game can't be read. */
export function WhereLabel() {
  const map = useDev((s) => s.game.state?.map);

  if (map) {
    return (
      <div className="flex min-w-0 flex-1 items-center gap-2">
        <Tip tip={map}>
          <p className={cn(TITLE_CLASS, "min-w-0")}>
            <Dot on />
            <span className="truncate">
              <WarpSpot />
            </span>
          </p>
        </Tip>
        <LoadingGate>
          <EventPlaying />
        </LoadingGate>
      </div>
    );
  }

  return (
    <div className="min-w-0 flex-1">
      <ErrorTip />
    </div>
  );
}

function WarpSpot() {
  const map = useDev((s) => s.game.state?.map);
  const warpMap = useDev((s) => s.lastWarp?.map);
  const warpSpot = useDev((s) => s.lastWarp?.spot);
  const places = useDev((s) => s.options.places);

  return warpMap === map ? warpSpot : map && mapName(map, places);
}

function ErrorTip() {
  const error = useDev((s) => s.game.error);

  return (
    <Tip focusable tip={error}>
      <p className={TITLE_CLASS}>
        <Dot on={false} />
        {error ? "Game not running" : "Looking for the game"}
      </p>
    </Tip>
  );
}

function LoadingGate({ children }: React.PropsWithChildren) {
  const loading = useDev((s) => !!s.game.state?.loading);

  return loading ? (
    <Badge variant="gold">
      <LoaderCircle className="animate-spin" />
      Loading
    </Badge>
  ) : (
    children
  );
}

function EventPlaying() {
  const event = useDev((s) => !!s.game.state?.event);

  return event && <Badge variant="gold">Event Playing</Badge>;
}

/** Whether the game is read: filled and pinging while it is, hollow when
 * it isn't. */
function Dot({ on }: { on: boolean }) {
  return (
    <span aria-hidden className="relative flex size-2 shrink-0">
      {on && (
        <span className="absolute inline-flex size-full animate-ping rounded-full bg-primary opacity-50" />
      )}
      <span
        className={cn(
          "relative inline-flex size-2 rounded-full",
          on ? "bg-primary" : "border-[1.5px] border-ink-faint",
        )}
      />
    </span>
  );
}
