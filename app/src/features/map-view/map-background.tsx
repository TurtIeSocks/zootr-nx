import { KeyColors } from "@/components/key-colors";
import { noteClass } from "@/components/styles";
import { Label } from "@/components/ui/label";
import { FollowTheme } from "@/features/map-view/follow-theme";
import { PickedColor } from "@/features/map-view/picked-color";
import { useUi } from "@/stores/ui";

/** The colour behind the maps, for the map's settings. None picked means
 * the pane's own surface, so a light or dark theme keeps its own. */
export function MapBackground() {
  return (
    <div className="flex flex-col gap-1.5">
      <div className="flex items-center justify-between gap-2">
        <Label>Background</Label>
        <div className="flex items-center gap-1">
          <FollowTheme />
          <PickedColor />
        </div>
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
