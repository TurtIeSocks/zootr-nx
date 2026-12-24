import { BasicDialog, CancelFooter } from "@/components/dialogs";
import { RequestError } from "@/components/request-error";
import { Button } from "@/components/ui/button";
import { clearMap, keepZones, taken } from "@/features/map-view/clear-map";
import { usePanelStore } from "@/features/map-view/panel-store";
import { count } from "@/lib/format";
import { useBusy, useRun } from "@/lib/request";
import { RequestProvider } from "@/lib/request-provider";
import type { Clearing } from "@/stores/moments-pages";
import { useShell } from "@/stores/shell";

/** Asks before clearing a map of its zones, and says what goes. */
export function ClearDialog() {
  const clearing = useShell((s) => s.pages?.clearing);

  if (!clearing) return null;

  const { label, takes } = clearing;

  return (
    <BasicDialog
      open
      onClose={keepZones}
      title={`Clear ${label}`}
      description={`This takes away ${taken(takes)}.`}
    >
      <RequestProvider inline>
        <p className="text-[13px] text-ink-muted">
          Checks, switches and exits go back to their rooms, and links between
          two rooms stay.
          {takes.kept > 0 &&
            ` So do the places of their own, like a grotto or a house's inside (${count(takes.kept, "zone")}).`}
          {takes.locks > 0 &&
            ` ${count(takes.locks, "locked door")} inside a single room can't stay without its zones, so logic opens what's behind.`}
        </p>
        <RequestError />
        <CancelFooter>
          <ConfirmButton clearing={clearing} />
        </CancelFooter>
      </RequestProvider>
    </BasicDialog>
  );
}

/** The button that clears the map. */
function ConfirmButton({ clearing }: { clearing: Clearing }) {
  const panel = usePanelStore();
  const busy = useBusy();
  const run = useRun();

  return (
    <Button
      variant="destructive"
      disabled={busy}
      onClick={() => run(() => clearMap(panel, clearing))}
    >
      {busy ? "Clearing…" : "Clear"}
    </Button>
  );
}
