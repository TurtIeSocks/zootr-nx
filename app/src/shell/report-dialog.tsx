import { commands } from "@/bindings";
import { BasicDialog, RequestForm } from "@/components/dialogs";
import { Button } from "@/components/ui/button";
import { Label } from "@/components/ui/label";
import { Textarea } from "@/components/ui/textarea";
import { call } from "@/lib/api";
import { zipText } from "@/lib/checks/report";
import { RequestProvider } from "@/lib/request-provider";
import { askSavePath, ZIP } from "@/lib/save-file";
import {
  closeReport,
  fileIssue,
  pageNow,
  reportNow,
  setReportNote,
  useReport,
} from "@/stores/report";
import { useRoute } from "@/stores/route";

/** What the zip holds, as the dialog lists it. */
const HOLDS = [
  "The app's version, your system and the page you're on",
  "Your installed seed's settings and its share line",
  "The seed's spoiler",
  "The app log, the last generate log and the last live log",
  "Your save's slots and options, never the account",
];

/** What the zip holds about a run, as the dialog lists it. */
const RUN_HOLDS = [
  "The app's version, your system and the page you're on",
  "This run's seed settings and its share line",
  "The seed's spoiler",
  "This run's logs",
  "This run's save slots and options, never the account",
];

/** Saves the zip where the player picks, about the open run when there
 * is one, then opens the issue it goes with. Nothing happens if the
 * picker is cancelled. */
async function send() {
  const report = reportNow();
  const run = useRoute.getState().run;
  const name = await commands.reportName(run);
  const path = await askSavePath(name, ZIP);
  if (!path) return;
  await call(commands.reportSave(path, pageNow(), zipText(report), run));
  closeReport();
  await fileIssue(report);
}

/** Opens the issue with the dialog's texts and no zip. */
async function issueOnly() {
  const report = reportNow();
  closeReport();
  await fileIssue(report);
}

/** What happened, which the player types. */
function NoteField() {
  const note = useReport((s) => s.note);
  return (
    <div className="flex flex-col gap-1.5">
      <Label htmlFor="report-note">What happened</Label>
      <Textarea
        id="report-note"
        rows={5}
        placeholder="What you did, what you expected and what you saw."
        value={note}
        onChange={(e) => setReportNote(e.target.value)}
      />
    </div>
  );
}

/** What the app already saw, when it saw anything. */
function Known() {
  const known = useReport((s) => s.known);
  if (known === "") return null;
  return (
    <div className="flex flex-col gap-1.5">
      <p className="text-[13px] text-ink-muted">
        What the app already saw, which goes in its own field on the issue:
      </p>
      <pre className="max-h-28 overflow-auto whitespace-pre-wrap rounded-md bg-surface px-3 py-2 font-mono text-[12px] text-ink-muted">
        {known}
      </pre>
    </div>
  );
}

/** What the zip holds, for the page showing. */
function Holds() {
  const outside = useRoute((s) => s.run === null);
  return (
    <div className="text-[13px] text-ink-muted">
      <p>The report holds:</p>
      <ul className="mt-1 list-disc pl-5">
        {(outside ? HOLDS : RUN_HOLDS).map((h) => (
          <li key={h}>{h}</li>
        ))}
      </ul>
    </div>
  );
}

/** The Report a bug dialog. Mount it once per window. */
export function ReportDialog() {
  const open = useReport((s) => s.open);
  return (
    <BasicDialog
      open={open}
      onClose={closeReport}
      title="Report a bug"
      description="Open Issue is enough for most bugs. When the game or a seed fails, Save Report first: it saves a zip with your settings, spoiler, save and logs to attach to the issue. It includes the spoiler, so whoever reads the issue can see your seed."
    >
      <RequestProvider inline>
        <RequestForm
          submit="Save Report"
          onSubmit={send}
          start={
            <Button
              type="button"
              variant="secondary"
              className="sm:mr-auto"
              onClick={() => void issueOnly()}
            >
              Open Issue
            </Button>
          }
        >
          <NoteField />
          <Known />
          <Holds />
        </RequestForm>
      </RequestProvider>
    </BasicDialog>
  );
}
