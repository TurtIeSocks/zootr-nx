import { GhostButton } from "@/components/buttons/ghost";
import { KeyColors } from "@/components/key-colors";
import { noteClass } from "@/components/styles";
import { ColorPicker } from "@/components/ui/color-picker";
import { Label } from "@/components/ui/label";
import { useUi } from "@/stores/ui";

/** The Daylight surface, for when the stylesheet hasn't been read. */
const FALLBACK = "#ffffff";

/** The surface the maps draw on with no colour picked, as the theme has it. */
const surface = () =>
  getComputedStyle(document.documentElement)
    .getPropertyValue("--surface")
    .trim() || FALLBACK;

/** The colour behind the maps, for the map's settings. None picked means
 * the pane's own surface, so a light or dark theme keeps its own. */
export function MapBackground() {
  return (
    <div className="flex flex-col gap-1.5">
      <div className="flex items-center justify-between gap-2">
        <Label>Background</Label>
        <BackgroundPicker />
      </div>
      <KeyColors onPick={(color) => useUi.setPath("mapBackground", color)} />
      <p className={noteClass}>
        The maps draw on this. Lower its opacity to see through a pop out whose
        background is Transparent. Magenta is safest for a stream: green keys
        out the green in the map art
      </p>
    </div>
  );
}

/** The colour picker and its reset to the theme's. It subscribes to the
 * colour picked. */
function BackgroundPicker() {
  const [color, setColor] = useUi.usePath("mapBackground");

  return (
    <div className="flex items-center gap-1">
      {color !== null && (
        <GhostButton onClick={() => setColor(null)}>
          Follow the theme
        </GhostButton>
      )}
      <ColorPicker
        mode="hex"
        value={color ?? surface()}
        onChange={setColor}
        aria-label="Map background colour"
        className="size-6 rounded-sm"
      />
    </div>
  );
}
