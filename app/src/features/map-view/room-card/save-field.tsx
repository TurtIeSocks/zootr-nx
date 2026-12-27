import { useEffect, useRef, useState } from "react";
import { Input } from "@/components/ui/input";
import { useRefill } from "@/features/map-view/room-card/use-refill";
import { useWrite } from "@/features/map-view/room-card/use-write";
import { SubmitButton } from "@/features/map-view/submit-button";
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
  /** Its button's word. */
  verb?: string;
  /** Off whatever it says. */
  off?: boolean;
  /** Takes the cursor, its text selected, and then calls `onReady`. The
   * undo keys stay the map's until it's typed in or left. */
  ready?: boolean;
  onReady?: () => void;
}

/** A line of a rule to edit and save, after which the logic is read
 * again. Save is off until it says something new. */
export function SaveField({
  value,
  label,
  save,
  mono = false,
  placeholder,
  verb = "Save",
  off = false,
  ready = false,
  onReady,
}: SaveFieldProps) {
  const write = useWrite();
  const input = useRef<HTMLInputElement>(null);

  const [draft, setDraft] = useState(value);

  const saved = useRefill(value, draft, setDraft);

  const next = draft.trim();

  useEffect(() => {
    const field = input.current;
    if (!ready || !field) return;
    field.focus();
    field.select();
    field.dataset.untouched = "true";
    onReady?.();
  }, [ready, onReady]);

  return (
    <form
      className="mt-1 flex items-center gap-1"
      onSubmit={(e) => {
        e.preventDefault();
        write(async () => {
          await save(next);
          saved();
        });
      }}
    >
      <Input
        aria-label={label}
        placeholder={placeholder}
        value={draft}
        ref={input}
        onChange={(e) => {
          setDraft(e.target.value);
          delete e.target.dataset.untouched;
        }}
        onBlur={(e) => {
          delete e.target.dataset.untouched;
        }}
        className={cn("h-7 text-xs", mono && "font-mono")}
        boxClassName="flex-1"
        clearable={false}
      />
      <SubmitButton off={off || !next || next === value}>{verb}</SubmitButton>
    </form>
  );
}
