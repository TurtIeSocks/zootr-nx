import { commands, events, type QuickReport } from "@/bindings";
import { CommandError, call } from "@/lib/api";
import { beeps } from "@/lib/beeps";
import { toast } from "@/lib/toast";
import { once } from "@/stores/once";

/** Shows the quick reports' folder in the file browser. */
export const showQuickReports = () => call(commands.revealQuickReports());

/** Says how a quick report went, by sound first: the player is in the
 * game. */
function said({ error }: QuickReport) {
  const saved = error === null;
  beeps(saved);
  if (saved) {
    toast.success("Quick report saved", {
      action: { label: "Show", run: () => void showQuickReports() },
    });
  } else {
    // The backend logged it already.
    toast.error(new CommandError(`The quick report wasn't saved: ${error}`));
  }
}

/** Listens for the quick reports the backend saves. */
const started = once(() =>
  events.quickReport.listen(({ payload }) => said(payload)),
);

export const { init, stop } = started;
