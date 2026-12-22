import { Ruler } from "lucide-react";
import { TipButton } from "@/components/tip-button";
import { usePanel } from "@/features/map-view/panel-store";
import { closeRuler, openRuler } from "@/features/map-view/ruler-tool";
import { useDevTools } from "@/stores/config";
import { useShell } from "@/stores/shell";

/** Takes the ruler out or puts it away, under dev mode's button, with
 * Developer Tools on. */
export function RulerButton() {
  const devTools = useDevTools();

  if (!devTools) return null;

  return <RulerToggle />;
}

/** The button, lit while the ruler is out. The world map has no one scale,
 * so it can't be taken out there. */
function RulerToggle() {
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
