import {
  Brush,
  Eraser,
  FoldHorizontal,
  PaintBucket,
  WandSparkles,
} from "lucide-react";
import { TipButton } from "@/components/tip-button";
import { closePaint, openPaint, PAINTS } from "@/features/map-view/paint-tool";
import type { PaintTool } from "@/stores/moments-pages";
import { useShell } from "@/stores/shell";

/** Props for {@link PaintButton}. */
interface PaintButtonProps {
  tool: PaintTool;
  /** The map is flat. */
  off: boolean;
}

const ICONS = {
  auto: WandSparkles,
  gaps: FoldHorizontal,
  bucket: PaintBucket,
  brush: Brush,
  eraser: Eraser,
};

/** Takes one of the paint's tools out or puts it away, lit while it's
 * out. */
export function PaintButton({ tool, off }: PaintButtonProps) {
  const on = useShell((s) => s.pages?.paint?.tool === tool);

  const { label, tip } = PAINTS[tool];
  const Icon = ICONS[tool];

  return (
    <TipButton
      label={label}
      pressed={on}
      variant={on ? "selected" : "secondary"}
      className="shadow-md"
      disabled={off}
      tip={
        off
          ? "Show the map in 3D first: paint goes on its ground"
          : on
            ? "Put the paint away (Esc)"
            : tip
      }
      onClick={() => (on ? closePaint() : openPaint(tool))}
    >
      <Icon />
    </TipButton>
  );
}
