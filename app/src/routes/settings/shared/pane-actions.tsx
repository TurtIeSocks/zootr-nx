import { Shuffle } from "lucide-react";
import type { MouseEvent } from "react";
import { Tip } from "@/components/tip";
import { Button } from "@/components/ui/button";
import type { Pane } from "@/lib/drift";
import { useRequest } from "@/lib/request";
import { PaneResetButton } from "@/routes/settings/shared/pane-reset-button";

/** Props for {@link PaneActions}. */
interface PaneActionsProps {
  pane: Pane;
  /** What Randomize randomizes. */
  tip: string;
  onRandomize: (e: MouseEvent<HTMLButtonElement>) => void;
}

/** A pane's Randomize, held off while its request runs, then its resets. */
export function PaneActions({ pane, tip, onRandomize }: PaneActionsProps) {
  return (
    <div className="flex flex-wrap gap-2">
      <PaneRandomize tip={tip} onRandomize={onRandomize} />
      <PaneResetButton pane={pane} />
    </div>
  );
}

/** The pane's Randomize button. Subscribes to its request. */
function PaneRandomize({ tip, onRandomize }: Omit<PaneActionsProps, "pane">) {
  const { busy } = useRequest();

  return (
    <Tip tip={tip}>
      <Button variant="ghost" disabled={busy} onClick={onRandomize}>
        <Shuffle />
        Randomize
      </Button>
    </Tip>
  );
}
