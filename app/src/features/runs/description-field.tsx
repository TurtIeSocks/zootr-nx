import { Plus } from "lucide-react";
import { useState } from "react";
import { linkClass } from "@/components/styles";
import { NoteField } from "@/features/runs/note-field";
import type { RunFieldProps } from "@/features/runs/run-field-props";
import { cn } from "@/lib/utils";

/** The description, behind a link until it's asked for. Holds whether it
 * was. */
export function DescriptionField({ draft, onChange }: RunFieldProps) {
  const [describing, setDescribing] = useState(false);

  if (describing) return <NoteField draft={draft} onChange={onChange} />;

  return (
    <button
      type="button"
      className={cn(
        linkClass,
        "inline-flex items-center gap-1.5 self-start text-[13px] text-ink-muted no-underline hover:text-ink",
      )}
      onClick={() => setDescribing(true)}
    >
      <Plus className="size-3.5" />
      Add a description
    </button>
  );
}
