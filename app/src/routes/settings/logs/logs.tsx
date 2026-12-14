import {
  createContext,
  memo,
  type ReactNode,
  useContext,
  useEffect,
  useMemo,
} from "react";
import type { Level } from "@/bindings";
import { InlineError } from "@/components/callout";
import { Help } from "@/components/help";
import { HiddenMenu } from "@/components/log-view/hidden-menu";
import { PICKED } from "@/components/log-view/line";
import { LogPage } from "@/components/log-view/log-page";
import { LinesCopyButton, LogScope } from "@/components/log-view/log-scope";
import { GrepInput, OpenLogButton } from "@/components/log-view/log-tools";
import { Tail } from "@/components/log-view/tail";
import { useLine, useLogStore } from "@/components/log-view/use-selection";
import { CutText, Tip } from "@/components/tip";
import { Badge } from "@/components/ui/badge";
import { Switch } from "@/components/ui/switch";
import { useAttention } from "@/lib/logs/attention";
import { type AppLog, LEVELS, textOf, visible } from "@/lib/logs/lines";
import { cn } from "@/lib/utils";
import { useAppLog } from "@/stores/app-log";
import { useDevTools } from "@/stores/config";
import { useRoute } from "@/stores/route";
import { followRunLog, useRunLog } from "@/stores/run-log";
import { useUi } from "@/stores/ui";

/** Each level's badge. */
const BADGES: Record<Level, "danger" | "gold" | "default"> = {
  error: "danger",
  warn: "gold",
  info: "default",
  debug: "default",
};

/** The levels Errors only hides. */
const QUIET: Level[] = ["info", "warn"];

/** The log the page shows: the app's, or in a run the run's. */
const Source = createContext(useAppLog);

/** The lines shown, after the filter and the hidden levels. */
function useShown() {
  const grep = useUi((s) => s.logs.grep);
  const hidden = useUi((s) => s.logs.hidden);

  const lines = useContext(Source)((s) => s.lines);

  const dev = useDevTools();

  return useMemo(
    () => visible(lines, grep, hidden, dev),
    [lines, grep, hidden, dev],
  );
}

/** The app's own log, live, or in a run the run's: what its file kept,
 * then its new lines. */
export function Logs() {
  const run = useRoute((s) => s.run);

  if (run === null) return <LogsOf run={false} />;

  return <RunLogs key={run} run={run} />;
}

/** Follows run `run`'s log while the page shows it. */
function RunLogs({ run }: { run: string }) {
  useEffect(() => followRunLog(run), [run]);

  return (
    <Source.Provider value={useRunLog}>
      <LogsOf run />
    </Source.Provider>
  );
}

/** The page over the log in {@link Source}. It reads nothing itself: only
 * {@link LogLines} follows the lines. The app's log alone clears the
 * sidebar's dot. */
function LogsOf({ run }: { run: boolean }): ReactNode {
  return (
    <LogScope>
      <LogPage
        note={<FileNote run={run} />}
        tools={
          <>
            <LogsGrep />
            <div className="flex items-center gap-2 text-ink-muted text-xs">
              <ErrorsSwitch />
              Errors only
            </div>
            <LevelsMenu />
            <LinesCopyButton<AppLog["lines"][number]> textOf={textOf} />
            <LogsFileButton run={run} />
          </>
        }
      >
        {!run && <Attend />}
        <LogsError />
        <LogLines />
      </LogPage>
    </LogScope>
  );
}

/** Filters the log by what its lines say. */
function LogsGrep() {
  const [grep, setGrep] = useUi.usePath("logs.grep");

  return <GrepInput value={grep} onChange={setGrep} />;
}

/** Picks which levels the log shows. Debug is there only with developer
 * tools on. */
function LevelsMenu() {
  const [hidden, setHidden] = useUi.usePath("logs.hidden");

  const levels = useDevTools() ? LEVELS : LEVELS.filter((l) => l !== "debug");

  const off = levels.filter((l) => hidden.includes(l)).length;

  return (
    <HiddenMenu
      label="Levels"
      heading="Show These Levels"
      options={levels}
      hidden={hidden}
      onHiddenChange={setHidden}
      off={off}
      itemClassName="capitalize"
    />
  );
}

/** The switch that hides info and warn: on while both are hidden.
 * Subscribes to the hidden levels. */
function ErrorsSwitch() {
  const [hidden, setHidden] = useUi.usePath("logs.hidden");

  const on = QUIET.every((l) => hidden.includes(l));

  return (
    <Switch
      aria-label="Errors only"
      checked={on}
      onCheckedChange={(next) =>
        setHidden(
          next
            ? [...hidden, ...QUIET.filter((l) => !hidden.includes(l))]
            : hidden.filter((l) => !QUIET.includes(l)),
        )
      }
    />
  );
}

/** Counts the lines as shown while the page is open, which clears the
 * sidebar's dot, and brings a line asked for into view and picks it. */
function Attend() {
  const [reveal, setReveal] = useAttention.usePath("reveal");

  const store = useLogStore();
  const next = useContext(Source)((s) => s.next);

  useEffect(() => useAttention.setPath("seen", next), [next]);
  useEffect(() => {
    if (reveal === undefined) return;
    const row = document.querySelector(`[data-line-id="${reveal}"]`);
    if (!row) return;
    store.setState({ ids: new Set([reveal]), anchor: reveal });
    row.scrollIntoView?.({ block: "center" });
    setReveal(undefined);
  }, [reveal, store, setReveal]);

  return null;
}

/** Says where the log is written, or why it isn't. */
function FileNote({ run }: { run: boolean }) {
  const unsaved = useContext(Source)((s) => s.unsaved);

  return (
    <div className="flex min-w-0 items-center gap-2">
      <span className="font-medium text-sm">{run ? "Run Log" : "App Log"}</span>
      <Help topic="app-logs" />
      {unsaved && (
        <Tip focusable tip={unsaved}>
          <Badge variant="danger">Not Saving to a File</Badge>
        </Tip>
      )}
    </div>
  );
}

/** Shows the log's file in its folder. */
function LogsFileButton({ run }: { run: boolean }) {
  const file = useContext(Source)((s) => s.file);

  return <OpenLogButton log={file} what={run ? "run's log" : "app's log"} />;
}

/** Why the store last failed. */
function LogsError() {
  const failed = useContext(Source)((s) => s.error);

  return <InlineError error={failed} className="px-4 pt-2" />;
}

/** The lines shown, in a box that follows new ones. */
function LogLines() {
  const shown = useShown();
  const source = useContext(Source);

  return (
    <Tail
      shown={shown}
      next={() => source.getState().next}
      empty="Nothing logged yet"
    >
      {shown.map((l) => (
        <LogRow key={l.id} line={l} />
      ))}
    </Tail>
  );
}

/** One line: when, how bad, and what. A cut-off line shows whole on
 * hover. Memoized, and it reads its own pick. */
const LogRow = memo(function LogRow({
  line,
}: {
  line: AppLog["lines"][number];
}) {
  const { selected, pointer } = useLine(line.id);

  return (
    <div
      data-line
      data-line-id={line.id}
      data-selected={selected || undefined}
      {...pointer}
      className={cn(
        PICKED,
        "grid grid-cols-[auto_3.5rem_minmax(0,1fr)] items-center gap-3 px-4 py-0.75 transition-colors duration-(--duration-fast) hover:bg-surface-hover",
      )}
    >
      <span className="text-ink-faint tabular-nums">{line.time}</span>
      <Badge shape="square" variant={BADGES[line.level]}>
        {line.level}
      </Badge>
      <CutText text={line.text} />
    </div>
  );
});
