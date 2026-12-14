import { X } from "lucide-react";
import { Button } from "@/components/ui/button";
import { POPOVER_SURFACE } from "@/components/ui/popover";
import { usePanel, usePanelStore } from "@/features/map-view/panel-store";
import { LeftOut } from "@/features/map-view/selection-card/left-out";
import { SelectedNames } from "@/features/map-view/selection-card/selected-names";
import { SelectionForm } from "@/features/map-view/selection-card/selection-form";
import { RequestProvider } from "@/lib/request-provider";
import { cn } from "@/lib/utils";

/** Dev mode's Selection card (map rooms layer spec), under the map's
 * corner while checks are selected: one need, why or part written to them
 * all at once. It subscribes to dev mode and how many are selected. */
export function SelectionCard() {
  const dev = usePanel((s) => s.dev.on);
  const count = usePanel((s) => s.selected.size);

  const store = usePanelStore();

  if (!dev || count === 0) return null;

  return (
    <section
      aria-label="Selection"
      className={cn(
        POPOVER_SURFACE,
        "absolute top-full right-0 mt-2 max-h-[28rem] w-80 overflow-auto text-[13px]",
      )}
    >
      <RequestProvider>
        <header className="flex items-center gap-2">
          <h2 className="font-medium">{count} selected</h2>
          <Button
            size="icon-sm"
            variant="ghost"
            className="-my-1.5 -mr-1 ml-auto size-6"
            aria-label="Clear the selection"
            onClick={() => store.getState().unselect()}
          >
            <X />
          </Button>
        </header>
        <SelectedNames />
        <LeftOut />
        <SelectionForm />
      </RequestProvider>
    </section>
  );
}
