import { Slider } from "@/components/ui/slider";
import { useUi } from "@/stores/ui";

/** How solid a zone's tint is, on both maps. */
export function ZoneFill() {
  return (
    <div className="flex items-center gap-2 text-xs">
      <span id="map-zone-fill" className="shrink-0">
        Zone color
      </span>
      <Track />
      <Percent />
    </div>
  );
}

/** Picks it. */
function Track() {
  const [fill, setFill] = useUi.usePath("mapZoneFill");
  const debug = useUi((s) => s.mapDev);

  return (
    <Slider
      aria-labelledby="map-zone-fill"
      disabled={!debug}
      min={0}
      max={0.8}
      step={0.05}
      value={[fill]}
      onValueChange={([to = fill]) => setFill(to)}
    />
  );
}

/** Says it. */
function Percent() {
  const fill = useUi((s) => s.mapZoneFill);

  return (
    <span className="w-10 shrink-0 text-right text-ink-muted tabular-nums">
      {Math.round(fill * 100)}%
    </span>
  );
}
