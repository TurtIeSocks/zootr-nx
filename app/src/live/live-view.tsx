import { Flag, ListCollapse } from "lucide-react";
import {
  type FormEvent,
  type ReactNode,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { ArmedButton } from "@/components/armed-button";
import { InlineError } from "@/components/callout";
import { Help } from "@/components/help";
import { HiddenMenu } from "@/components/log-view/hidden-menu";
import { typing } from "@/components/log-view/keys";
import { LogPage } from "@/components/log-view/log-page";
import { LinesCopyButton, LogScope } from "@/components/log-view/log-scope";
import { GrepInput, OpenLogButton } from "@/components/log-view/log-tools";
import { Tail } from "@/components/log-view/tail";
import { useLogStore } from "@/components/log-view/use-selection";
import { WhilePlaying } from "@/components/not-playing";
import { Tip } from "@/components/tip";
import { TipButton } from "@/components/tip-button";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from "@/components/ui/popover";
import { Segmented } from "@/components/ui/segmented";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { useRequestState } from "@/lib/request";
import { LiveHeader, LiveRow, NoteRow } from "@/live/live-row";
import { fold, isRow, kindKey, textOf, visible, withHidden } from "@/live/rows";
import { Room, useColumnsStyle, useRoom } from "@/live/use-columns";
import { useFresh } from "@/live/use-fresh";
import { LiveDot } from "@/shell/status-pill";
import { clear, mark, useLive } from "@/stores/live";
import { useUi } from "@/stores/ui";

/** Muted values listed in the tooltip before it gives a count. */
const MUTED_LISTED = 20;

/** What the watcher is doing. */
const WATCHING = {
  Waiting: "Waiting for the game",
  Attaching: "Connecting to the game",
  Recording: "Recording",
};

/** Quiet hides unnamed values; All shows them. */
const VIEWS = [
  { id: true, label: "Quiet" },
  { id: false, label: "All" },
];

/** Says what the watcher is doing, when the session falls back to autosaves, and
 * why. */
function SourceNote() {
  const [state] = useLive.usePath("status.state");
  const stated = useLive((s) =>
    "reason" in s.status ? s.status.reason : null,
  );
  const [sessionReason] = useLive.usePath("session.reason");
  const [source] = useLive.usePath("session.source");
  const [unsaved] = useLive.usePath("unsaved");
  const on = state === "Recording";
  const reason = stated ?? (on && sessionReason);
  return (
    <div className="flex min-w-0 items-center gap-2">
      <LiveDot state={state} />
      <span className="font-medium text-sm">{WATCHING[state]}</span>
      <Help topic="live-status" />
      {on && source === "Saves" && <Badge variant="info">Autosaves</Badge>}
      {on && unsaved !== "" && (
        <Tip focusable tip={unsaved}>
          <Badge variant="danger">Not Saved to a File</Badge>
        </Tip>
      )}
      {reason && (
        <span className="truncate text-[13px] text-ink-faint">{reason}</span>
      )}
    </div>
  );
}

/** How many values are muted this session, listing them on hover. */
function MutedCount() {
  const [muted] = useLive.usePath("muted");
  if (muted.length === 0) return null;
  const more = muted.length - MUTED_LISTED;
  return (
    <Tooltip>
      <TooltipTrigger asChild tabIndex={0}>
        <span className="cursor-default whitespace-nowrap text-ink-faint text-xs">
          {muted.length} muted
        </span>
      </TooltipTrigger>
      <TooltipContent className="font-mono">
        {muted.slice(0, MUTED_LISTED).map((m) => (
          <div key={m.hash}>{m.name}</div>
        ))}
        {more > 0 && <div>and {more} more</div>}
      </TooltipContent>
    </Tooltip>
  );
}

/** What the log says with nothing in it. */
function Empty() {
  const [state] = useLive.usePath("status.state");
  return state === "Recording"
    ? "Waiting for changes"
    : "Recording starts when the game does";
}

/** Filters the log by name or change. */
function LiveGrep() {
  const [grep, setGrep] = useUi.usePath("live.grep");
  return <GrepInput value={grep} onChange={setGrep} />;
}

/** The log's view: Quiet or All. */
function ViewPicker() {
  const [quiet, setQuiet] = useUi.usePath("live.quiet");
  return <Segmented options={VIEWS} value={quiet} onValueChange={setQuiet} />;
}

/** The lines shown, after the view and the filter, folded if folding. */
function useShown() {
  const [items] = useLive.usePath("items");
  const [quiet] = useUi.usePath("live.quiet");
  const [grep] = useUi.usePath("live.grep");
  const [folding] = useUi.usePath("live.fold");
  const [hidden] = useUi.usePath("live.hiddenKinds");
  return useMemo(() => {
    const shown = visible(items, quiet, grep, hidden);
    return folding ? fold(shown) : shown;
  }, [items, quiet, grep, hidden, folding]);
}

/** Picks which kinds of value the log shows. */
function TypesMenu() {
  // The kinds are worked out once, in the selector, and come back as a
  // string: a new row of a kind already seen leaves the menu as it was.
  const seen = useLive((s) => kindKey(s.items));
  const [hidden, setHidden] = useUi.usePath("live.hiddenKinds");
  const kinds = useMemo(() => withHidden(seen, hidden), [seen, hidden]);
  return (
    <HiddenMenu
      label="Types"
      heading="Show These Types"
      options={kinds}
      hidden={hidden}
      onHiddenChange={setHidden}
      disabled={kinds.length === 0}
      className="max-h-80 overflow-y-auto"
      itemClassName="font-mono text-xs"
    />
  );
}

/** Marks the log with what happened, from a popover that M also opens.
 * Only while recording, since the session writes it. */
function MarkButton() {
  const [state] = useLive.usePath("status.state");
  const [open, setOpen] = useState(false);
  const on = state === "Recording";
  useEffect(() => {
    // A popover left open when recording stops stays shut on the next one.
    if (!on) {
      setOpen(false);
      return;
    }
    const key = (e: KeyboardEvent) => {
      if (e.key !== "m" || e.metaKey || e.ctrlKey || e.altKey || typing(e))
        return;
      e.preventDefault();
      setOpen(true);
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [on]);
  return (
    <Popover open={open && on} onOpenChange={setOpen}>
      <Tip
        wrap
        tip={
          on
            ? "Drops a note in the log at this moment (M)"
            : "Marks need a recording"
        }
      >
        <PopoverTrigger asChild>
          <Button size="sm" variant="ghost" disabled={!on}>
            <Flag />
            Mark
          </Button>
        </PopoverTrigger>
      </Tip>
      <PopoverContent align="end" className="w-72 p-2">
        <MarkForm onDone={() => setOpen(false)} />
      </PopoverContent>
    </Popover>
  );
}

/** Props for {@link MarkForm}. */
interface MarkFormProps {
  onDone: () => void;
}

/** The marker's text. Enter adds it; blank marks it "Mark". It mounts with
 * the popover, so each opening starts empty. */
function MarkForm({ onDone }: MarkFormProps) {
  const [what, setWhat] = useState("");
  const save = useRequestState({ inline: true });
  const submit = (e: FormEvent) => {
    e.preventDefault();
    save.run(async () => {
      await mark(what);
      onDone();
    });
  };
  return (
    <form onSubmit={submit}>
      <Input
        autoFocus
        aria-label="What happened?"
        placeholder="What happened?"
        className="h-7"
        value={what}
        onChange={(e) => setWhat(e.target.value)}
      />
      <InlineError error={save.error} className="mt-1" />
    </form>
  );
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

/** Shows the session log in its folder. */
function LiveLogButton() {
  const [log] = useLive.usePath("session.log");
  return <OpenLogButton log={log} what="session log" />;
}

/** Why the live store last failed. */
function LiveError() {
  const [failed] = useLive.usePath("error");
  return <InlineError error={failed} className="px-4 pt-2" />;
}

/** How many older rows went to the session log only. */
function Dropped() {
  const [dropped] = useLive.usePath("dropped");
  if (dropped === 0) return null;
  return (
    <p className="px-4 py-1 font-sans text-ink-faint">
      {dropped} older rows are only in the session log.
    </p>
  );
}

/** Props for {@link ColumnsBox}. */
interface ColumnsBoxProps {
  children: ReactNode;
}

/** Sets the column widths for the rows inside, fit to the log's width. A
 * divider drag redraws only this box, not the rows, whose elements stay
 * the same. */
function ColumnsBox({ children }: ColumnsBoxProps) {
  return (
    // Only a log too narrow for every column's minimum scrolls sideways.
    <div className="min-w-fit" style={useColumnsStyle()}>
      {children}
    </div>
  );
}

/** The watcher's log, live, in a run while it's the one playing. It reads
 * nothing itself: each tool reads its own setting, and only {@link Log}
 * follows the rows, so a new value redraws the log and its new row, not
 * the page. */
export function LiveView() {
  return (
    <WhilePlaying>
      <LogScope>
        <LivePage />
      </LogScope>
    </WhilePlaying>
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

/** The page, its tools over the log. */
function LivePage() {
  return (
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
  );
}

/** The rows shown, in a box that follows new ones. The one part that
 * redraws as rows arrive; each row already drawn skips its redraw. */
function Log() {
  const shown = useShown();
  const [log] = useLive.usePath("session.log");
  const fresh = useFresh(log ?? null);
  const box = useRef<HTMLDivElement>(null);
  const room = useRoom(box);
  return (
    <Tail
      shown={shown}
      next={() => useLive.getPath("next")}
      box={box}
      empty={<Empty />}
    >
      <Room.Provider value={room}>
        <ColumnsBox>
          <LiveHeader />
          <Dropped />
          {shown.map((i) =>
            isRow(i) ? (
              <LiveRow key={i.id} row={i} fresh={fresh(i.id)} />
            ) : (
              <NoteRow key={i.id} note={i} />
            ),
          )}
        </ColumnsBox>
      </Room.Provider>
    </Tail>
  );
}
