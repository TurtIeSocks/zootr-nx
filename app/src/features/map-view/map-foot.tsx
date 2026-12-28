import { Moon, Sun } from "lucide-react";
import { memo } from "react";
import { GLASS } from "@/features/map-view/glass";
import { MapPickHint } from "@/features/map-view/map-pick-hint";
import { PenHint } from "@/features/map-view/pen-hint";
import { SplitHint } from "@/features/map-view/split-hint";
import { useClock } from "@/features/map-view/use-clock";
import { WorkChip } from "@/features/map-view/work-chip";
import { hhmm, isDay } from "@/lib/clock";
import { cn } from "@/lib/utils";
import type { MapPlace } from "@/stores/moments-pages";
import { useShell } from "@/stores/shell";

/** Props for {@link MapFoot}. */
interface MapFootProps {
  place: MapPlace;
  /** What the map says about its art, by the level and the pause map. */
  note: string | null;
  /** How many pictures the level has. */
  pictures: number;
  clock?: boolean;
}

/** The map's bottom edge: what it's busy with, how to use the pen or
 * split a zone, what a card asks for on the map, the game's clock, and a note about its art. */
export const MapFoot = memo(function MapFoot({
  place,
  note,
  pictures,
  clock,
}: MapFootProps) {
  return (
    <div className="map-control absolute bottom-3 left-1/2 flex -translate-x-1/2 items-center gap-2">
      <WorkChip />
      <PenHint />
      <SplitHint />
      <MapPickHint />
      {clock && <Clock />}
      <ArtNote place={place} note={note} pictures={pictures} />
    </div>
  );
});

/** What the map says about its art, which says so too when every picture
 * failed to load. Subscribes to whether they did. */
function ArtNote({ place, note, pictures }: Omit<MapFootProps, "clock">) {
  const failed = useShell((s) => {
    const missing = s.pages?.mapView?.[place]?.missing?.length ?? 0;
    return missing > 0 && missing === pictures;
  });

  const said = note ?? (failed ? "No map art" : null);

  if (!said) return null;

  return (
    <p className={cn(GLASS, "rounded-full px-3 py-1 text-ink-muted text-xs")}>
      {said}
    </p>
  );
}

/** What the game's clock reads, asked again every second: nothing with
 * no game to read. Only this re-renders as it ticks. */
function Clock() {
  const clock = useClock();

  if (!clock) return null;

  return (
    <span
      className={cn(
        GLASS,
        "type-mono flex items-center gap-1.5 rounded-full px-3 py-1 text-[13px] font-medium",
      )}
    >
      {isDay(clock.hour) ? (
        <Sun aria-hidden className="size-4 shrink-0" />
      ) : (
        <Moon aria-hidden className="size-4 shrink-0" />
      )}
      {hhmm(clock)}
    </span>
  );
}
