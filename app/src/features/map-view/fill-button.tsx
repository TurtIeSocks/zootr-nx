import { Maximize } from "lucide-react";
import { TipButton } from "@/components/tip-button";
import { usePanel } from "@/features/map-view/panel-store";
import { useThree } from "@/features/map-view/use-three";
import { useUi } from "@/stores/ui";

const toggle = () => useUi.setPath("mapFill", !useUi.getState().mapFill);

/** Opens each map zoomed to fill the view, or whole. Not on the minimap,
 * which always fills, nor in 3D. */
export function FillButton() {
  const on = useUi((s) => s.mapFill);

  const bare = usePanel((s) => s.bare);
  const three = useThree();

  if (bare || three) return null;

  return (
    <TipButton
      label="Fill the view"
      pressed={on}
      variant={on ? "selected" : "secondary"}
      className="shadow-md"
      tip={
        on ? "Each map opens zoomed to fill the view" : "Zoom each map to fill"
      }
      onClick={toggle}
    >
      <Maximize />
    </TipButton>
  );
}
