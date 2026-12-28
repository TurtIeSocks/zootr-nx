import { X } from "lucide-react";
import { useEffect } from "react";
import { Button } from "@/components/ui/button";
import { POPOVER_SURFACE } from "@/components/ui/popover";
import { PaintOptions } from "@/features/map-view/paint-options";
import {
  askSave,
  closePaint,
  metresOf,
  PAINTS,
  paintChanged,
  paintNow,
  pickPaint,
  REACH,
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

/** The card, which Escape closes, dropping the paint, and Enter saves. `[`
 * and `]` change how far the brush and the eraser reach. */
function OpenCard() {
  usePutAway(closePaint);

  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key === "Enter" && !typing(e) && !onButton(e)) return askSave();
      const by = { "[": -REACH.step, "]": REACH.step }[e.key];
      const now = paintNow();
      if (!by || !now || typing(e)) return;
      const size = Math.min(Math.max(now.size + by, REACH.min), REACH.max);
      pickPaint({ size });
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
      <Whose />
      <PaintOptions />
      <Foot />
    </section>
  );
}

/** What's painted, and what's done with it. Close gaps paints nothing. */
function Foot() {
  const none = useShell((s) => s.pages?.paint?.tool === "gaps");

  if (none) return null;

  return (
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
      <Save />
    </footer>
  );
}

/** Whether a press is a button's own. */
const onButton = (e: KeyboardEvent) =>
  e.target instanceof Element && !!e.target.closest("button");

/** What the paint is saved as. */
function Whose() {
  const label = useShell((s) => s.pages?.paint?.zone?.label);

  const none = useShell((s) => s.pages?.paint?.tool === "gaps");

  if (none) return null;

  return <p className="text-xs">{label ? `Changes ${label}` : "A new zone"}</p>;
}

/** Saves the paint, once there's any to save. */
function Save() {
  const ready = useShell((s) => {
    const paint = s.pages?.paint;
    return !!paint && !paint.saving && paintChanged(paint);
  });
  const old = useShell((s) => s.pages?.paint?.zone !== undefined);

  return (
    <Button size="sm" disabled={!ready} onClick={askSave}>
      {old ? "Save" : "Save as a zone"}
    </Button>
  );
}

/** The tool out, by name. */
function Title() {
  const tool = useShell((s) => s.pages?.paint?.tool) ?? "bucket";

  return <h2 className="font-medium">{PAINTS[tool].label}</h2>;
}

/** How much is painted. */
function Size() {
  const count = useShell((s) => s.pages?.paint?.painted.size) ?? 0;

  return <span className="tabular-nums">{metresOf(count)}</span>;
}
