import type { SettingDef } from "@/bindings";
import { CancelFooter } from "@/components/dialogs";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { useShell } from "@/stores/shell";
import { openCard } from "./cards";
import { GoalGrid } from "./goal-grid";
import { SaveCard } from "./save-card";

/** Props for {@link GoalDialog}. */
interface GoalDialogProps {
  def: SettingDef;
}

/** The grid a card is picked on, open while the card is. Subscribes to
 * where the open card goes. */
export function GoalDialog({ def }: GoalDialogProps) {
  const at = useShell((s) => s.settings?.goal?.[def.id]?.edit?.at);

  return (
    <Dialog
      open={at !== undefined}
      onOpenChange={(o) => !o && openCard(def, undefined)}
    >
      <DialogContent className="flex max-h-[90vh] max-w-[min(1100px,calc(100%-4rem))] flex-col">
        <DialogHeader>
          <DialogTitle>{def.label}</DialogTitle>
          <DialogDescription>
            Everything picked is needed. A stepper asks for any number of a
            group on top.
          </DialogDescription>
        </DialogHeader>
        <div className="min-h-0 overflow-auto">
          <GoalGrid def={def} />
        </div>
        <CancelFooter>
          <SaveCard def={def} />
        </CancelFooter>
      </DialogContent>
    </Dialog>
  );
}
