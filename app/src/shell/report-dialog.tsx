import { commands } from "@/bindings";
import { BasicDialog, RequestForm } from "@/components/dialogs";
import { Button } from "@/components/ui/button";
import { call } from "@/lib/api";
import { zipText } from "@/lib/checks/report";
import { RequestProvider } from "@/lib/request-provider";
import { askSavePath, ZIP } from "@/lib/save-file";
import { Holds } from "@/shell/holds";
import { Known } from "@/shell/known";
import { NoteField } from "@/shell/note-field";
import {
  closeReport,
  fileIssue,
  pageNow,
  reportNow,
  useReport,
} from "@/stores/report";
import { useRoute } from "@/stores/route";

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
