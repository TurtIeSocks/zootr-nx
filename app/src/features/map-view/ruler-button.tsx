import { Ruler } from "lucide-react";
import { TipButton } from "@/components/tip-button";
import { usePanel } from "@/features/map-view/panel-store";
import { closeRuler, openRuler } from "@/features/map-view/ruler-tool";
import { useShell } from "@/stores/shell";

/** Takes the ruler out or puts it away, lit while it's out. The world map
 * has no one scale, so it can't be taken out there. */
export function RulerButton() {
  const on = useShell((s) => s.pages?.ruler) ?? false;

  const world = usePanel((s) => s.level.area === null);

  const off = world && !on;

  return (
    <TipButton
      label="Ruler"
      pressed={on}
      variant={on ? "selected" : "secondary"}
      className="shadow-md"
      disabled={off}
      tip={
        off
          ? "Open an area first: the world map isn't to scale"
          : on
            ? "Put the ruler away (Esc)"
            : "Measure on the map"
      }
      onClick={on ? closeRuler : openRuler}
    >
      <Ruler />
    </TipButton>
  );
}
