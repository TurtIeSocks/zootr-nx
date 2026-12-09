import { downloadDir, join } from "@tauri-apps/api/path";
import { save } from "@tauri-apps/plugin-dialog";
import { commands } from "@/bindings";
import { openIssue, reportUrl } from "@/checks/report";
import { BasicDialog, RequestForm } from "@/components/dialogs";
import { Label } from "@/components/ui/label";
import { Textarea } from "@/components/ui/textarea";
import { call } from "@/lib/api";
import { RequestProvider } from "@/lib/request-provider";
import { trailNow } from "@/shell/trail";
import { closeReport, setReportNote, useReport } from "@/stores/report";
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

/** The page the player is on, as the breadcrumb names it. */
const pageNow = () =>
  trailNow()
    .map((c) => c.label)
    .join(" / ");

/** Saves the zip where the player picks, about the open run when there
 * is one, then opens the issue it goes with. Nothing happens if the
 * picker is cancelled. */
async function send(note: string) {
  const run = useRoute.getState().run;
  const name = await commands.reportName(run);
  const dir = await downloadDir().catch(() => undefined);
  const path = await save({
    defaultPath: dir ? await join(dir, name) : name,
    filters: [{ name: "Zip", extensions: ["zip"] }],
  });
  if (!path) return;
  const page = pageNow();
  await call(commands.reportSave(path, page, note, run));
  closeReport();
  await openIssue((v) => reportUrl(note, page, v));
}

/** The Report a bug dialog. Mount it once per window. */
export function ReportDialog() {
  const { open, note } = useReport();
  const run = useRoute((s) => s.run);
  return (
    <BasicDialog
      open={open}
      onClose={closeReport}
      title="Report a bug"
      description="This saves a zip with your settings, spoiler, save and logs. Attach it to the issue that opens next. It includes the spoiler, so whoever reads the issue can see your seed."
    >
      <RequestProvider inline>
        <RequestForm submit="Save Report" onSubmit={() => send(note)}>
          <div className="flex flex-col gap-1.5">
            <Label htmlFor="report-note">What happened</Label>
            <Textarea
              id="report-note"
              rows={5}
              placeholder="Optional"
              value={note}
              onChange={(e) => setReportNote(e.target.value)}
            />
          </div>
          <div className="text-[13px] text-ink-muted">
            <p>The report holds:</p>
            <ul className="mt-1 list-disc pl-5">
              {(run === null ? HOLDS : RUN_HOLDS).map((h) => (
                <li key={h}>{h}</li>
              ))}
            </ul>
          </div>
        </RequestForm>
      </RequestProvider>
    </BasicDialog>
  );
}
