import { Label } from "@/components/ui/label";
import { Slider } from "@/components/ui/slider";
import { usePanel } from "@/features/map-view/panel-store";
import { PIN_SIZE } from "@/features/map-view/pin-size";
import { useUi } from "@/stores/ui";

/** A size the map's settings set. */
type SizePath = "mapPinSize" | "mapHintSize" | "mapRoomSize";

/** The map's sizes, one slider each: the check pins, the gossip stones,
 * and in dev mode its key doors and landmarks. */
export function MapSizes() {
  return (
    <div className="flex flex-col gap-1.5">
      <Label>Size</Label>
      <SizeRow label="Checks" path="mapPinSize" />
      <SizeRow label="Hints" path="mapHintSize" />
      <RoomSize />
    </div>
  );
}

/** The key doors' and landmarks' size, only in dev mode, which draws
 * them. It subscribes to dev mode. */
function RoomSize() {
  const dev = usePanel((s) => s.dev.on);

  if (!dev) return null;

  return <SizeRow label="Doors & landmarks" path="mapRoomSize" />;
}

/** Props for {@link SizeRow}. */
interface SizeRowProps {
  label: string;
  path: SizePath;
}

/** One size: its name, its slider and its percentage. */
function SizeRow({ label, path }: SizeRowProps) {
  return (
    <div className="flex items-center gap-3">
      <span className="w-28 shrink-0 text-xs text-ink-muted">{label}</span>
      <SizeSlider label={label} path={path} />
      <SizePercent path={path} />
    </div>
  );
}

/** The slider for one size. It subscribes to that size. */
function SizeSlider({ label, path }: SizeRowProps) {
  const [size, setSize] = useUi.usePath(path);

  return (
    <Slider
      aria-label={`${label} size`}
      min={PIN_SIZE.min}
      max={PIN_SIZE.max}
      step={PIN_SIZE.step}
      value={[size]}
      onValueChange={([n = 1]) => setSize(n)}
    />
  );
}

/** One size as a percentage. It subscribes to that size. */
function SizePercent({ path }: Pick<SizeRowProps, "path">) {
  const size = useUi((s) => s[path]);

  return (
    <span className="w-10 shrink-0 text-right text-xs tabular-nums text-ink-faint">
      {Math.round(size * 100)}%
    </span>
  );
}
