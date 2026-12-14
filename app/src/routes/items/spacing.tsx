import { TRACKER_MAX_GAP } from "@/bindings";
import { Label } from "@/components/ui/label";
import { useItems } from "@/stores/items";
import { set } from "./set";

/** The space between sections and between columns. */
export function Spacing() {
  return (
    <div className="flex flex-col gap-1">
      <Label htmlFor="items-gap" className="justify-between">
        Spacing
        <GapValue />
      </Label>
      <GapSlider />
    </div>
  );
}

/** The gap in pixels, beside the label. Subscribes to the gap. */
function GapValue() {
  const gap = useItems((s) => s.options.gap);

  return <span className="font-mono text-ink-muted text-xs">{gap}px</span>;
}

/** The slider that sets the gap. Subscribes to the gap. */
function GapSlider() {
  const gap = useItems((s) => s.options.gap);

  return (
    <input
      id="items-gap"
      type="range"
      min={0}
      max={TRACKER_MAX_GAP}
      value={gap}
      onChange={(e) => set({ gap: Number(e.target.value) })}
      className="w-full accent-primary"
    />
  );
}
