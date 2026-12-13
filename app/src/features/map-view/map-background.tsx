import { KeyColors } from "@/components/key-colors";
import { noteClass } from "@/components/styles";
import { Button } from "@/components/ui/button";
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
  const [color, setColor] = useUi.usePath("mapBackground");
  return (
    <div className="flex flex-col gap-1.5">
      <div className="flex items-center justify-between gap-2">
        <Label>Background</Label>
        <div className="flex items-center gap-1">
          {color !== null && (
            <Button size="sm" variant="ghost" onClick={() => setColor(null)}>
              Follow the theme
            </Button>
          )}
          <ColorPicker
            mode="hex"
            value={color ?? surface()}
            onChange={setColor}
            aria-label="Map background colour"
            className="size-6 rounded-sm"
          />
        </div>
      </div>
      <KeyColors onPick={setColor} />
      <p className={noteClass}>
        The maps draw on this. Lower its opacity to see through a pop out whose
        background is Transparent. Magenta is safest for a stream: green keys
        out the green in the map art
      </p>
    </div>
  );
}
