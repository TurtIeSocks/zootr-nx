import { useState } from "react";
import { Input } from "@/components/ui/input";
import { usePanelStore } from "@/features/map-view/panel-store";
import { SubmitButton } from "@/features/map-view/submit-button";
import { useRun } from "@/lib/request";
import { cn } from "@/lib/utils";

/** Props for {@link SaveField}. */
interface SaveFieldProps {
  /** What it says as it stands. */
  value: string;
  /** The field's label. */
  label: string;
  /** Writes what it says now. */
  save: (value: string) => Promise<unknown>;
  /** In code's type, as a need is. */
  mono?: boolean;
  placeholder?: string;
}

/** A line of a rule to edit and save, after which the logic is read
 * again. Save is off until it says something new. */
export function SaveField({
  value,
  label,
  save,
  mono = false,
  placeholder,
}: SaveFieldProps) {
  const run = useRun();
  const store = usePanelStore();

  const [draft, setDraft] = useState(value);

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
        placeholder={placeholder}
        value={draft}
        onChange={(e) => setDraft(e.target.value)}
        className={cn("h-7 text-xs", mono && "font-mono")}
        boxClassName="flex-1"
        clearable={false}
      />
      <SubmitButton off={!next || next === value}>Save</SubmitButton>
    </form>
  );
}
