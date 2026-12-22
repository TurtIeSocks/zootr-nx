import { X } from "lucide-react";
import { useEffect } from "react";
import { Button } from "@/components/ui/button";
import { POPOVER_SURFACE } from "@/components/ui/popover";
import { closeRuler } from "@/features/map-view/ruler-tool";
import { MeasureCard } from "@/features/measure";
import { typing } from "@/lib/typing";
import { cn } from "@/lib/utils";
import { useDevTools } from "@/stores/config";
import { useShell } from "@/stores/shell";

/** The measuring tool's card, under the map's corner while the ruler is
 * out. */
export function RulerCard() {
  const on = useShell((s) => s.pages?.ruler);

  const devTools = useDevTools();

  if (!on || !devTools) return null;

  return <OpenCard />;
}

/** The card, which Escape closes. It's taken before a check's or a room's
 * card sees it, which would close too. */
function OpenCard() {
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || typing(e)) return;
      e.stopPropagation();
      closeRuler();
    };
    window.addEventListener("keydown", key, true);
    return () => window.removeEventListener("keydown", key, true);
  }, []);

  return (
    <section
      aria-label="Ruler"
      className={cn(
        POPOVER_SURFACE,
        "flex max-h-[min(40rem,65vh)] flex-col gap-2 overflow-auto text-[13px]",
      )}
    >
      <header className="flex items-center gap-2">
        <h2 className="font-medium">Ruler</h2>
        <Button
          size="icon-sm"
          variant="ghost"
          className="-my-1.5 -mr-1 ml-auto size-6"
          aria-label="Put the ruler away"
          onClick={closeRuler}
        >
          <X />
        </Button>
      </header>
      <p className="text-ink-faint text-xs">
        Click two places on the map, or measure in the game with Start and Stop
      </p>
      <MeasureCard />
    </section>
  );
}
