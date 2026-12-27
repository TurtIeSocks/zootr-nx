import type { MapGround } from "@/bindings";
import { Slider } from "@/components/ui/slider";
import { bandOf, groundKey, useHead, within } from "@/features/map-view/ground";
import { usePanel } from "@/features/map-view/panel-store";
import { useAllFloors } from "@/features/map-view/shown-levels";
import { useMapShown } from "@/features/map-view/use-map-shown";
import type { Level } from "@/lib/map/levels";
import { useShell } from "@/stores/shell";

/** Hides the ground above a height, on the area shown until it's put back
 * to the top. On a dungeon floor shown alone it goes no further than the
 * floor. */
export function CutSlider() {
  const state = usePanel((s) => s.state);
  const level = usePanel((s) => s.level);

  const shown = useMapShown(state, level);

  const head = useHead(groundKey(state, level.area ?? "", shown));

  if (head.status !== "ok") return null;

  return (
    <div className="flex items-center gap-2 text-xs">
      <span id="map-cut" className="shrink-0">
        Cut away
      </span>
      <Track level={level} head={head.data} />
      <Height level={level} head={head.data} />
    </div>
  );
}

/** Props for {@link Track} and {@link Height}. */
interface CutProps {
  level: Level;
  head: MapGround;
}

/** The heights the cut goes between, in m: the floor's, shown alone. */
function useRange({ level, head }: CutProps) {
  const all = useAllFloors();

  const { low, high } = bandOf(head.floors, all ? null : level.floor);

  return {
    low: Math.floor(low ?? head.spread[0] ?? 0),
    high: Math.ceil(high ?? head.heights[1] ?? 0),
  };
}

/** The height the ground is cut above, none where it isn't. */
function useCut(area: string, range: ReturnType<typeof useRange>) {
  const picked = useShell((s) => s.pages?.mapCut?.[area]);

  return within(range, picked);
}

/** Picks the height, the top for no cut. */
function Track(props: CutProps) {
  const range = useRange(props);
  const cut = useCut(props.level.area ?? "", range);

  const area = props.level.area ?? "";
  const { low, high } = range;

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
function Height(props: CutProps) {
  const range = useRange(props);
  const cut = useCut(props.level.area ?? "", range);

  return (
    <span className="w-24 shrink-0 text-right text-ink-muted tabular-nums">
      {cut === undefined ? "nothing" : `above ${cut.toFixed(1)} m`}
    </span>
  );
}
