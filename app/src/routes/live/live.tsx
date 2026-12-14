import { ListCollapse } from "lucide-react";
import { ArmedButton } from "@/components/armed-button";
import { InlineError } from "@/components/callout";
import { LogPage } from "@/components/log-view/log-page";
import { LinesCopyButton, LogScope } from "@/components/log-view/log-scope";
import { GrepInput, OpenLogButton } from "@/components/log-view/log-tools";
import { useLogStore } from "@/components/log-view/use-selection";
import { WhilePlaying } from "@/components/not-playing";
import { Tip } from "@/components/tip";
import { TipButton } from "@/components/tip-button";
import { Segmented } from "@/components/ui/segmented";
import { textOf } from "@/lib/live/rows";
import { Log } from "@/routes/live/log";
import { MarkButton } from "@/routes/live/mark-button";
import { MutedCount } from "@/routes/live/muted-count";
import { SourceNote } from "@/routes/live/source-note";
import { TypesMenu } from "@/routes/live/types-menu";
import { clear, useLive } from "@/stores/live";
import { useUi } from "@/stores/ui";

/** Quiet hides unnamed values; All shows them. */
const VIEWS = [
  { id: true, label: "Quiet" },
  { id: false, label: "All" },
];

/** The watcher's log, live, in a run while it's the one playing. It reads
 * nothing itself: each tool reads its own setting, and only {@link Log}
 * follows the rows, so a new value redraws the log and its new row, not
 * the page. */
export function Live() {
  return (
    <WhilePlaying>
      <LogScope>
        <LogPage
          note={<SourceNote />}
          tools={
            <>
              <ViewPicker />
              <LiveGrep />
              <TypesMenu />
              <FoldButton />
              <MutedCount />
              <MarkButton />
              <ClearButton />
              <LinesCopyButton textOf={textOf} />
              <LiveLogButton />
            </>
          }
        >
          <LiveError />
          <Log />
        </LogPage>
      </LogScope>
    </WhilePlaying>
  );
}

/** The log's view: Quiet or All. */
function ViewPicker() {
  const [quiet, setQuiet] = useUi.usePath("live.quiet");

  return <Segmented options={VIEWS} value={quiet} onValueChange={setQuiet} />;
}

/** Filters the log by name or change. */
function LiveGrep() {
  const [grep, setGrep] = useUi.usePath("live.grep");

  return <GrepInput value={grep} onChange={setGrep} />;
}

/** Folds back to back changes of one value, or stops. */
function FoldButton() {
  const [folding, setFolding] = useUi.usePath("live.fold");

  return (
    <TipButton
      label="Fold repeats"
      tip={
        folding
          ? "Repeats of one value fold into one row"
          : "Fold repeats of one value into one row"
      }
      variant={folding ? "secondary" : "ghost"}
      pressed={folding}
      onClick={() => setFolding(!folding)}
    >
      <ListCollapse />
    </TipButton>
  );
}

/** Clears every line, and the selection with them. */
function ClearButton() {
  const store = useLogStore();

  return (
    <Tip tip="Clear every line">
      <ArmedButton
        size="sm"
        verb="clear"
        onAct={() => {
          clear();
          store.getState().clear();
        }}
      >
        Clear
      </ArmedButton>
    </Tip>
  );
}

/** Shows the session log in its folder. */
function LiveLogButton() {
  const log = useLive((s) => s.session?.log);

  return <OpenLogButton log={log} what="session log" />;
}

/** Why the live store last failed. */
function LiveError() {
  const failed = useLive((s) => s.error);

  return <InlineError error={failed} className="px-4 pt-2" />;
}
