import { Slider } from "@/components/ui/slider";
import { groundKey, useHead } from "@/features/map-view/ground";
import { usePanel } from "@/features/map-view/panel-store";
import { useMapShown } from "@/features/map-view/use-map-shown";
import { useShell } from "@/stores/shell";

/** Hides the ground above a height, on the area shown until it's put back
 * to the top. */
export function CutSlider() {
  const state = usePanel((s) => s.state);
  const level = usePanel((s) => s.level);

  const shown = useMapShown(state, level);

  const area = level.area ?? "";

  const head = useHead(groundKey(state, area, shown));

  if (head.status !== "ok") return null;

  return (
    <div className="flex items-center gap-2 text-xs">
      <span id="map-cut" className="shrink-0">
        Cut away
      </span>
      <Track
        area={area}
        low={Math.floor(head.data.spread[0] ?? 0)}
        high={Math.ceil(head.data.heights[1] ?? 0)}
      />
      <Height area={area} />
    </div>
  );
}

/** The height `area`'s ground is cut above, none where it isn't. */
const useCut = (area: string) => useShell((s) => s.pages?.mapCut?.[area]);

/** Props for {@link Track}. */
interface TrackProps {
  area: string;
  /** The heights it goes between, in m. */
  low: number;
  high: number;
}

/** Picks the height, the top for no cut. */
function Track({ area, low, high }: TrackProps) {
  const cut = useCut(area);

  return (
    <Slider
      aria-labelledby="map-cut"
      min={low}
      max={high}
      step={0.5}
      value={[cut ?? high]}
      onValueChange={([y = high]) =>
        useShell.setPath(`pages.mapCut.${area}`, y >= high ? undefined : y)
      }
    />
  );
}

/** Says the height picked. */
function Height({ area }: { area: string }) {
  const cut = useCut(area);

  return (
    <span className="w-24 shrink-0 text-right text-ink-muted tabular-nums">
      {cut === undefined ? "nothing" : `above ${cut.toFixed(1)} m`}
    </span>
  );
}
