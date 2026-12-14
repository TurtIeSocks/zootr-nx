import { memo } from "react";
import { PICKED } from "@/components/log-view/line";
import { useLine } from "@/components/log-view/use-selection";
import type { Note } from "@/lib/live/rows";
import { cn } from "@/lib/utils";

/** Each kind of note's ink. */
const TONES: Record<Note["tone"], string> = {
  start: "text-primary-ink",
  end: "text-ink-faint",
  mark: "text-gold-ink",
};

/** Where a session starts or ends, or a marker, centred between
 * hairlines. Memoized, and it reads its own pick. */
export const NoteRow = memo(function NoteRow({ note }: { note: Note }) {
  const { selected, pointer } = useLine(note.id);

  return (
    <p
      data-line
      data-selected={selected || undefined}
      {...pointer}
      className={cn(
        PICKED,
        "flex items-center gap-3 px-4 pt-3 pb-1.5 font-medium font-sans before:h-px before:flex-1 before:bg-line after:h-px after:flex-1 after:bg-line",
        TONES[note.tone],
      )}
    >
      {note.note}
    </p>
  );
});
