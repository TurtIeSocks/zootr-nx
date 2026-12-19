import type { SettingDef } from "@/bindings";
import { Button } from "@/components/ui/button";
import { useRun } from "@/lib/request";
import { useShell } from "@/stores/shell";
import { asksNothing, saveCard } from "./cards";

/** Props for {@link SaveCard}. */
interface SaveCardProps {
  def: SettingDef;
}

/** Saves the open card into the goal. Off while it asks for nothing.
 * Subscribes to the card. */
export function SaveCard({ def }: SaveCardProps) {
  const card = useShell((s) => s.settings?.goal?.[def.id]?.edit?.card);

  const run = useRun();

  return (
    <Button
      disabled={!card || asksNothing(card)}
      onClick={() => {
        const edit = useShell.getState().settings?.goal?.[def.id]?.edit;
        if (edit) run(() => saveCard(def, edit));
      }}
    >
      Save
    </Button>
  );
}
