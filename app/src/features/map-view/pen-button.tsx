import { Pentagon } from "lucide-react";
import { useEffect } from "react";
import { TipButton } from "@/components/tip-button";
import { closePen, openPen } from "@/features/map-view/outline-draft";
import { usePanel } from "@/features/map-view/panel-store";
import { useShell } from "@/stores/shell";

/** Draws a new zone on the map (draw the logic spec, 2), beside the ruler
 * in dev mode. */
export function PenButton() {
  const dev = usePanel((s) => s.dev.on);

  if (!dev) return null;

  return <PenToggle />;
}

/** The button, lit while the pen is out or an outline is being drawn. The
 * world map has no floor to draw on. The pen goes with the button. */
function PenToggle() {
  const out = useShell((s) => s.pages?.pen) ?? false;
  const drawing = useShell(
    (s) => s.pages?.outline !== undefined && !s.pages.outline.sorted,
  );

  const world = usePanel((s) => s.level.area === null);

  const on = out || drawing;
  const off = world && !on;

  useEffect(() => closePen, []);

  return (
    <TipButton
      label="Draw a zone"
      pressed={on}
      variant={on ? "selected" : "secondary"}
      className="shadow-md"
      disabled={off}
      tip={
        off
          ? "Open an area first: a zone is drawn on its floor"
          : on
            ? "Stop drawing (Esc)"
            : "Draw a zone"
      }
      onClick={on ? closePen : openPen}
    >
      <Pentagon />
    </TipButton>
  );
}
