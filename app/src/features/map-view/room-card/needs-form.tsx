import { useState } from "react";
import { Input } from "@/components/ui/input";
import { usePanelStore } from "@/features/map-view/panel-store";
import { SubmitButton } from "@/features/map-view/submit-button";
import { useRun } from "@/lib/request";

/** Props for {@link NeedsForm}. */
interface NeedsFormProps {
  /** The need as it stands. */
  needs: string;
  /** The field's label. */
  label: string;
  /** Writes the new need. */
  save: (needs: string) => Promise<unknown>;
}

/** A need to edit and save, after which the logic is read again. Save is
 * off until it says something new. */
export function NeedsForm({ needs, label, save }: NeedsFormProps) {
  const run = useRun();
  const store = usePanelStore();

  const [draft, setDraft] = useState(needs);

  const next = draft.trim();

  return (
    <form
      className="mt-1 flex items-center gap-1"
      onSubmit={(e) => {
        e.preventDefault();
        run(async () => {
          await save(next);
          store.getState().dev.reload?.();
        });
      }}
    >
      <Input
        aria-label={label}
        value={draft}
        onChange={(e) => setDraft(e.target.value)}
        className="h-7 font-mono text-xs"
        boxClassName="flex-1"
        clearable={false}
      />
      <SubmitButton off={!next || next === needs}>Save</SubmitButton>
    </form>
  );
}
