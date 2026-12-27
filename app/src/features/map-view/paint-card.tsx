import { X } from "lucide-react";
import { useEffect } from "react";
import { Button } from "@/components/ui/button";
import { POPOVER_SURFACE } from "@/components/ui/popover";
import { PaintOptions } from "@/features/map-view/paint-options";
import {
  closePaint,
  PAINTS,
  paintNow,
  REACH,
  setPaint,
  undoPaint,
  wipePaint,
} from "@/features/map-view/paint-tool";
import { usePutAway } from "@/features/map-view/use-put-away";
import { typing } from "@/lib/typing";
import { cn } from "@/lib/utils";
import { useShell } from "@/stores/shell";

/** The paint's card, beside the tools while it's out. */
export function PaintCard() {
  const on = useShell((s) => s.pages?.paint !== undefined);

  if (!on) return null;

  return <OpenCard />;
}

/** The card, which Escape closes. `[` and `]` change how far the brush and
 * the eraser reach. */
function OpenCard() {
  usePutAway(closePaint);

  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      const by = { "[": -REACH.step, "]": REACH.step }[e.key];
      const now = paintNow();
      if (!by || !now || typing(e)) return;
      const size = Math.min(Math.max(now.size + by, REACH.min), REACH.max);
      setPaint({ size });
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, []);

  return (
    <section
      aria-label="Paint"
      className={cn(POPOVER_SURFACE, "flex flex-col gap-3 text-[13px]")}
    >
      <header className="flex items-center gap-2">
        <Title />
        <Button
          size="icon-sm"
          variant="ghost"
          className="-my-1.5 -mr-1 ml-auto size-6"
          aria-label="Put the paint away"
          onClick={closePaint}
        >
          <X />
        </Button>
      </header>
      <PaintOptions />
      <footer className="flex items-center gap-2">
        <Size />
        <Button
          size="sm"
          variant="secondary"
          className="ml-auto"
          onClick={undoPaint}
        >
          Undo
        </Button>
        <Button size="sm" variant="secondary" onClick={wipePaint}>
          Clear
        </Button>
      </footer>
      <p className="text-ink-faint text-xs">A test: nothing here is saved</p>
    </section>
  );
}

/** The tool out, by name. */
function Title() {
  const tool = useShell((s) => s.pages?.paint?.tool) ?? "bucket";

  return <h2 className="font-medium">{PAINTS[tool].label}</h2>;
}

/** How much is painted: a square is half a metre wide. */
function Size() {
  const count = useShell((s) => s.pages?.paint?.painted.size) ?? 0;

  return <span className="tabular-nums">{Math.round(count / 4)} m²</span>;
}
