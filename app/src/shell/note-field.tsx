import { Label } from "@/components/ui/label";
import { Textarea } from "@/components/ui/textarea";
import { setReportNote, useReport } from "@/stores/report";

/** What happened, which the player types. */
export function NoteField() {
  return (
    <div className="flex flex-col gap-1.5">
      <Label htmlFor="report-note">What happened</Label>
      <NoteText />
    </div>
  );
}

/** The field the note is typed in. It reads the note, so typing draws it
 * alone. */
function NoteText() {
  const note = useReport((s) => s.note);

  return (
    <Textarea
      id="report-note"
      rows={5}
      placeholder="What you did, what you expected and what you saw."
      value={note}
      onChange={(e) => setReportNote(e.target.value)}
    />
  );
}
