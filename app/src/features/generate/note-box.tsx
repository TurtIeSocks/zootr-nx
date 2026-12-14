import { Textarea } from "@/components/ui/textarea";
import { useShell } from "@/stores/shell";

/** The name dialog's description. Subscribes to the draft. */
export function NoteBox() {
  const note = useShell((s) => s.play?.generate?.name?.note ?? "");

  return (
    <Textarea
      aria-label="Description"
      placeholder="Description"
      value={note}
      onChange={(e) =>
        useShell.setPath("play.generate.name.note", e.target.value)
      }
    />
  );
}
