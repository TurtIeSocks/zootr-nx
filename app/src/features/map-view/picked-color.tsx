import { ColorPicker } from "@/components/ui/color-picker";
import { useUi } from "@/stores/ui";

/** The Daylight surface, for when the stylesheet hasn't been read. */
const FALLBACK = "#ffffff";

/** The surface the maps draw on with no colour picked, as the theme has it. */
const surface = () =>
  getComputedStyle(document.documentElement)
    .getPropertyValue("--surface")
    .trim() || FALLBACK;

/** The picker for the colour behind the maps. It subscribes to the colour
 * picked. */
export function PickedColor() {
  const [color, setColor] = useUi.usePath("mapBackground");

  return (
    <ColorPicker
      mode="hex"
      value={color ?? surface()}
      onChange={setColor}
      aria-label="Map background colour"
      className="size-6 rounded-sm"
    />
  );
}
