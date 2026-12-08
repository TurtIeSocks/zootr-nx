import { Check, CircleAlert, CircleStop, Loader2 } from "lucide-react";
import { useEffect, useState } from "react";
import type { ModNote } from "@/bindings";
import { Callout, InlineError } from "@/components/callout";
import { linkClass } from "@/components/styles";
import { toast } from "@/lib/toast";
import { useCopied } from "@/lib/use-copied";
import {
  generateLog,
  type StepRow,
  type Steps,
  stepName,
  useSeeds,
} from "@/stores/seeds";

/** A note naming this many pieces or fewer shows them without a click. */
const OPEN_UP_TO = 5;

/** How long a step runs before its hint shows, in milliseconds. */
const HINT_AFTER = 10_000;

/** Seconds as the step list shows them. */
const seconds = (secs: number) => `${secs.toFixed(1)} s`;

/** Why a step that runs long may be slow, where something helps. */
function hint(row: StepRow) {
  if (row.step === "dump" && row.detail.startsWith("extracting")) {
    return "A first run extracts about 230 MB of the dump once. Later seeds reuse it.";
  }
}

/** The running or last generate run's steps, in the folder that started
 * it: Archipelago for a slot (`ap`), Standard for the rest. Why the last
 * job failed shows right under them. */
export function GenerateSteps({ ap = false }: { ap?: boolean }) {
  const [failure] = useSeeds.usePath("steps.failure");
  const [runAp] = useSeeds.usePath("steps.ap");
  useListed(ap);
  return (
    <>
      <StepList ap={ap} />
      {!ap && <ModNotes />}
      <InlineError error={!!runAp === ap ? failure : undefined} />
    </>
  );
}

/** Counts this step list as on screen while it is, so a run of its kind
 * doesn't toast its progress. */
function useListed(ap: boolean) {
  useEffect(() => {
    const path = ap ? "listed.ap" : "listed.standard";
    useSeeds.setPath(path, (n) => n + 1);
    return () => useSeeds.setPath(path, (n) => n - 1);
  }, [ap]);
}

/** What the last seed's mods lost to the seed or each other, once it's
 * built: where two mods or a mod and the seed changed the same thing. */
function ModNotes() {
  const [notes] = useSeeds.usePath("modNotes");
  const [generating] = useSeeds.usePath("generating");
  if (generating || notes.length === 0) return null;
  return (
    <Callout tone="gold" icon={CircleAlert} className="items-start">
      <div className="flex flex-col gap-0.5">
        <span>Some mods overlap, so parts of them were left out:</span>
        <ul aria-label="Mod overlaps" className="list-disc pl-4">
          {notes.map((note) => (
            <li key={note.line}>
              <Note note={note} />
            </li>
          ))}
        </ul>
      </div>
    </Callout>
  );
}

/** One note, which opens to the pieces it counts: open already when they
 * are few, since a text mod can lose hundreds of lines. */
function Note({ note }: { note: ModNote }) {
  if (note.pieces.length === 0) return note.line;
  return (
    <details open={note.pieces.length <= OPEN_UP_TO}>
      <summary className="cursor-pointer">{note.line}</summary>
      <ul className="max-h-48 overflow-auto pl-1 font-mono text-[12px] text-ink-muted">
        {note.pieces.map((piece) => (
          <li key={piece}>{piece}</li>
        ))}
      </ul>
    </details>
  );
}

/** The run's steps, or nothing before one ran in this folder. */
function StepList({ ap }: { ap: boolean }) {
  const [steps] = useSeeds.usePath("steps");
  const [generating] = useSeeds.usePath("generating");
  // A rebuild's run has no log of its own.
  const [rebuilt] = useSeeds.usePath("rebuilt");
  const [open, setOpen] = useState(false);
  // A run that failed before its first step has nothing to show.
  if (!steps || (!steps.rows.length && !generating)) return null;
  if (!!steps.ap !== ap) return null;
  if (steps.end?.kind === "done" && !open) {
    return (
      <div className="flex items-center gap-2 text-[13px] text-ink-muted">
        <Check className="size-3.5 text-primary-ink" />
        {rebuilt ? "Rebuilt" : "Generated"} in {seconds(steps.secs)}
        <button
          type="button"
          className={linkClass}
          onClick={() => setOpen(true)}
        >
          Details
        </button>
        {!rebuilt && <CopyLog />}
      </div>
    );
  }
  return (
    <div className="flex flex-col gap-1 text-[13px]">
      <ul aria-label="Steps" className="flex flex-col gap-1">
        {steps.rows.map((row, i) => (
          <StepLine
            key={`${row.step}-${row.started}`}
            row={row}
            failed={steps.end?.kind === "failed" && i === steps.rows.length - 1}
            running={generating && row.secs === null}
          />
        ))}
      </ul>
      {!generating && <Ending steps={steps} log={!rebuilt} />}
    </div>
  );
}

/** Props for {@link StepLine}. */
interface StepLineProps {
  row: StepRow;
  /** The run failed in this step. */
  failed: boolean;
  /** It's the step running now. */
  running: boolean;
}

/** How a step stands, and the mark each state shows. */
const MARKS = {
  failed: { Icon: CircleAlert, label: "Failed", className: "text-danger-ink" },
  running: {
    Icon: Loader2,
    label: "Running",
    className: "animate-spin text-ink-muted",
  },
  stopped: { Icon: CircleStop, label: "Stopped", className: "text-ink-muted" },
  done: { Icon: Check, label: "Done", className: "text-primary-ink" },
} as const;

/** One step: a check and its time once ended, a spinner and a live timer
 * while it runs. A step the run failed or stopped in shows no time, since
 * its clock stopped with the run. */
function StepLine({ row, failed, running }: StepLineProps) {
  const state = failed
    ? "failed"
    : running
      ? "running"
      : row.secs === null
        ? "stopped"
        : "done";
  // A failed step stops its clock even before the run's answer lands.
  const ticking = state === "running";
  const now = useNow(ticking);
  const { Icon, label, className } = MARKS[state];
  const secs = ticking
    ? (now - row.started) / 1000
    : state === "failed"
      ? null
      : row.secs;
  const long = ticking && now - row.started > HINT_AFTER;
  return (
    <li className="flex flex-col">
      <span className="flex items-center gap-2">
        <Icon aria-label={label} className={`size-3.5 ${className}`} />
        <span>{stepName(row.step)}</span>
        {row.detail && <span className="text-ink-muted">{row.detail}</span>}
        {secs !== null && (
          <span className="ml-auto font-mono text-ink-muted">
            {seconds(secs)}
          </span>
        )}
      </span>
      {long && hint(row) && (
        <span className="pl-5.5 text-ink-muted">{hint(row)}</span>
      )}
    </li>
  );
}

/** `Date.now()`, kept current while `ticking`. */
function useNow(ticking: boolean) {
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    if (!ticking) return;
    const timer = setInterval(() => setNow(Date.now()), 100);
    return () => clearInterval(timer);
  }, [ticking]);
  return now;
}

/** How a run that didn't finish ended, and its log when it has one. */
function Ending({ steps, log }: { steps: Steps; log: boolean }) {
  const stopped = steps.end?.kind === "stopped";
  return (
    <div className="flex items-center gap-2 text-ink-muted">
      {stopped && <CircleStop className="size-3.5" />}
      {stopped && <span>{steps.stopped ?? "Stopped"}</span>}
      {log && <CopyLog />}
    </div>
  );
}

/** Copies the run's log, for a bug report. */
function CopyLog() {
  const { copied, flash } = useCopied();
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(await generateLog());
      flash("log");
    } catch (e) {
      toast.error(e);
    }
  };
  return (
    <button type="button" className={`${linkClass} ml-auto`} onClick={copy}>
      {copied ? "Copied" : "Copy Log"}
    </button>
  );
}
