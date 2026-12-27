import { Box } from "lucide-react";
import { TipButton } from "@/components/tip-button";
import { useCanThree } from "@/features/map-view/use-three";
import { useUi } from "@/stores/ui";

const toggle = () => useUi.setPath("mapThree", !useUi.getState().mapThree);

/** Shows the area in 3D or flat, while debug is on (map in 3D spec, 1). */
export function ThreeButton() {
  const on = useUi((s) => s.mapThree);

  if (!useCanThree()) return null;

  return (
    <TipButton
      label="3D"
      pressed={on}
      variant={on ? "selected" : "secondary"}
      className="shadow-md"
      tip={on ? "Back to the flat map" : "Show it in 3D"}
      onClick={toggle}
    >
      <Box />
    </TipButton>
  );
}
