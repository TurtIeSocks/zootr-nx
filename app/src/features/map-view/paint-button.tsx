import { PaintBucket } from "lucide-react";
import { useEffect } from "react";
import { TipButton } from "@/components/tip-button";
import { closePaint, openPaint } from "@/features/map-view/paint-tool";
import { useThree } from "@/features/map-view/use-three";
import { useShell } from "@/stores/shell";

/** Takes the 3D map's paint out or puts it away, lit while it's out. The
 * flat map has no ground to paint. */
export function PaintButton() {
  const on = useShell((s) => s.pages?.paint !== undefined);

  const three = useThree();

  useEffect(() => {
    if (!three) closePaint();
  }, [three]);

  return (
    <TipButton
      label="Paint"
      pressed={on}
      variant={on ? "selected" : "secondary"}
      className="shadow-md"
      disabled={!three}
      tip={
        !three
          ? "Show the map in 3D first: paint goes on its ground"
          : on
            ? "Put the paint away (Esc)"
            : "Paint the ground (a test)"
      }
      onClick={on ? closePaint : openPaint}
    >
      <PaintBucket />
    </TipButton>
  );
}
