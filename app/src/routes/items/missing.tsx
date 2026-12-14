import { GhostButton } from "@/components/buttons/ghost";
import { noteClass } from "@/components/styles";
import { ColorPicker } from "@/components/ui/color-picker";
import { Label } from "@/components/ui/label";
import { fadedHex } from "@/lib/items/layout";
import { useItems } from "@/stores/items";
import { set } from "./set";

/** The color laid over missing items. Following the background, they
 * look faded; a color of their own keeps them whole under a color key. */
export function Missing() {
  return (
    <div className="flex flex-col gap-1.5">
      <div className="flex items-center justify-between gap-2">
        <Label>Missing items</Label>
        <div className="flex items-center gap-1">
          <FollowBackground />
          <MissingPicker />
        </div>
      </div>
      <MissingNote />
    </div>
  );
}

/** The button that hands the color back to the background, shown while
 * missing items have one of their own. Subscribes to that color. */
function FollowBackground() {
  const own = useItems((s) => s.options.missing !== null);

  if (!own) return null;

  return (
    <GhostButton onClick={() => set({ missing: null })}>
      Follow background
    </GhostButton>
  );
}

/** The missing items' color picker. Subscribes to that color and the
 * background it falls back to. */
function MissingPicker() {
  const missing = useItems((s) => s.options.missing);
  const background = useItems((s) => s.options.background);

  return (
    <ColorPicker
      mode="hex"
      value={missing ?? fadedHex(background)}
      onChange={(missing) => set({ missing })}
      aria-label="Missing items color"
    />
  );
}

/** What the missing items' color does. Subscribes to that color. */
function MissingNote() {
  const own = useItems((s) => s.options.missing !== null);

  return (
    <p className={noteClass}>
      {own
        ? "Laid over each missing item, so the background never shows through"
        : "Faded into the background. If your key eats them, pick a color and opacity of their own"}
    </p>
  );
}
