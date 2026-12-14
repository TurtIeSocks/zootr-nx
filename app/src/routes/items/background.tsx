import { KeyColors } from "@/components/key-colors";
import { noteClass } from "@/components/styles";
import { ColorPicker } from "@/components/ui/color-picker";
import { Label } from "@/components/ui/label";
import { useItems } from "@/stores/items";
import { set } from "./set";

/** The grid's background color, for OBS to key out or to see through. Its
 * opacity shows the game only on a pop out whose background is
 * Transparent; anywhere else it fades into what's behind. The picker takes
 * any color; the key buttons below it are shortcuts, on a row of their own
 * so the narrow sidebar never squeezes the picker out. */
export function Background() {
  return (
    <div className="flex flex-col gap-1.5">
      <div className="flex items-center justify-between gap-2">
        <Label>Background</Label>
        <BackgroundPicker />
      </div>
      <KeyColors onPick={(color) => set({ background: color })} />
      <p className={noteClass}>
        Lower its opacity to see through a pop out whose background is
        Transparent. For a stream, key out its color. Magenta is safest: green
        also keys out green icons like the Forest Medallion
      </p>
    </div>
  );
}

/** The background's color picker. Subscribes to the background. */
function BackgroundPicker() {
  const background = useItems((s) => s.options.background);

  return (
    <ColorPicker
      mode="hex"
      value={background}
      onChange={(background) => set({ background })}
      aria-label="Background color"
    />
  );
}
