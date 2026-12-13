import { LoaderCircle } from "lucide-react";
import type React from "react";
import { Tip } from "@/components/tip";
import { Badge } from "@/components/ui/badge";
import { cn } from "@/lib/utils";
import { area } from "@/routes/dev/areas";
import { useDev } from "@/stores/dev";

const TITLE_CLASS =
  "flex items-center gap-2 font-semibold text-[15px] leading-5";

/** Where Link is: the last warp's spot while he's still on its map, else
 * the area, then the area and map id, and what holds the game up. Or why
 * the game can't be read. */
export function WhereLabel() {
  const map = useDev((s) => s.game.state?.map);

  if (map) {
    return (
      <div className="min-w-0 flex-1">
        <p className={TITLE_CLASS}>
          <Dot on />
          <span className="truncate">
            <WarpSpot />
          </span>
        </p>
        <p className="mt-0.5 flex flex-wrap items-center gap-x-1.5 gap-y-0.5 text-[12.5px] text-ink-faint">
          <span>{area(map)}</span>
          <span aria-hidden>·</span>
          <span className="type-mono">{map}</span>
          <LoadingGate>
            <EventPlaying />
          </LoadingGate>
        </p>
      </div>
    );
  }

  return (
    <div className="min-w-0 flex-1">
      <ErrorTip />
      <p className="type-mono mt-0.5 text-ink-faint text-xs">—</p>
    </div>
  );
}

function WarpSpot() {
  return useDev((s) => {
    const warp = s.lastWarp;
    const map = s.game.state?.map;
    return warp?.map === map ? warp?.spot : map && area(map);
  });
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
