import { FilePen } from "lucide-react";
import { Button } from "@/components/ui/button";
import { usePanelStore } from "@/features/map-view/panel-store";
import { useBusy, useRun } from "@/lib/request";

/** Props for {@link OverrideButton}. */
interface OverrideButtonProps {
  /** What it overrides, for its label. */
  what: string;
  /** Writes the entry of yours and opens it. */
  write: () => Promise<unknown>;
}

/** Writes an entry of yours over a derived one, its needs filled in, and
 * opens it in the editor, then reads the logic again. It subscribes to the
 * request around it. */
export function OverrideButton({ what, write }: OverrideButtonProps) {
  const busy = useBusy();
  const run = useRun();
  const store = usePanelStore();

  return (
    <Button
      size="sm"
      variant="secondary"
      className="mt-1 h-6 px-2 text-xs"
      aria-label={`Override ${what}`}
      disabled={busy}
      onClick={() =>
        run(async () => {
          await write();
          store.getState().dev.reload?.();
        })
      }
    >
      <FilePen className="size-3.5" />
      Override
    </Button>
  );
}
