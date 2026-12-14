import {
  ChevronDownIcon,
  CircleStop,
  ClipboardPaste,
  Hash,
  Loader2,
  Sparkles,
} from "lucide-react";
import { useState } from "react";
import type { RunRow } from "@/bindings";
import { Button } from "@/components/ui/button";
import {
  ButtonGroup,
  ButtonGroupSeparator,
} from "@/components/ui/button-group";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { WhyButton } from "@/components/why-button";
import { SeedDialog } from "@/routes/play/seed-dialog";
import { ShareDialog } from "@/routes/play/share-dialog";
import { generateRun } from "@/stores/run-play";
import { type Steps, stepName, stopGenerate, useSeeds } from "@/stores/seeds";
import { fix } from "@/stores/shell";

/** Why an Archipelago run has no file to build from, or "". */
function noFile({ run }: RunRow) {
  return run.kind.type === "ap" && !run.kind.file
    ? `${run.name}'s slot file wasn't kept: make a new playthrough from it`
    : "";
}

/** Props for {@link GenerateButton}. */
interface GenerateButtonProps {
  row: RunRow;
  /** The run has a seed already: a secondary Generate again. */
  again?: boolean;
}

/** Generates and installs the run's seed, a random one. Before the first
 * seed it's a split button whose menu takes a seed number or a share code.
 * While its job runs it shows the step and turns into Stop on hover.
 * Blocked, it stays hoverable and its tooltip says why. */
export function GenerateButton({ row, again = false }: GenerateButtonProps) {
  const mine = useSeeds((s) => s.generating && s.steps?.of?.run === row.run.id);
  const blocked = useSeeds((s) => s.blocked);
  const busy = useSeeds((s) => s.busy);

  // biome-ignore lint/plugin: the menu's items open a dialog and each dialog closes itself, so both write the one choice.
  const [dialog, setDialog] = useState<"seed" | "share">();

  if (mine) return <Progress />;

  const why = noFile(row) || blocked;
  const go = (
    <WhyButton
      className="min-w-[160px]"
      disabled={busy}
      variant={again ? "secondary" : "default"}
      why={why}
      onWhy={() => fix(why)}
      onClick={() => void generateRun(row.run.id, null)}
    >
      {busy ? <Loader2 className="animate-spin" /> : <Sparkles />}
      {again ? "Generate again" : "Generate"}
    </WhyButton>
  );

  // An Archipelago slot brings its own seed, and a seed already made is
  // made again at random.
  if (again || row.run.kind.type === "ap") return go;

  const close = () => setDialog(undefined);

  return (
    <>
      <ButtonGroup>
        {go}
        <ButtonGroupSeparator />
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <Button
              className="w-10 px-0"
              aria-label="More ways to generate"
              disabled={busy || !!why}
            >
              <ChevronDownIcon />
            </Button>
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end">
            <DropdownMenuItem onSelect={() => setDialog("seed")}>
              <Hash />
              Generate with a seed…
            </DropdownMenuItem>
            <DropdownMenuItem onSelect={() => setDialog("share")}>
              <ClipboardPaste />
              Paste a share code…
            </DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
      </ButtonGroup>
      <SeedDialog id={row.run.id} open={dialog === "seed"} onClose={close} />
      <ShareDialog id={row.run.id} open={dialog === "share"} onClose={close} />
    </>
  );
}

/** How many of the job's steps have ended. */
const doneOf = ({ steps }: { steps: Steps | null }) => {
  let done = 0;
  for (const r of steps?.rows ?? []) if (r.secs !== null) done++;
  return done;
};

/** How many steps the job's bar counts: at least one, and every row. */
const totalOf = ({ steps }: { steps: Steps | null }) =>
  Math.max(steps?.total ?? 0, steps?.rows.length ?? 0, 1);

/** The running job: its step and count over a fill that grows as steps
 * end. Hover or focus shows Stop, which a click asks for. */
function Progress() {
  const stopping = useSeeds((s) => s.stopping);

  return (
    <Button
      className="group/gen relative isolate min-w-[228px] justify-start overflow-hidden"
      aria-label={stopping ? "Stopping" : "Stop"}
      disabled={stopping}
      onClick={stopGenerate}
    >
      <Fill />
      {stopping ? (
        <>
          <Loader2 className="animate-spin" />
          Stopping…
        </>
      ) : (
        <>
          <Now />
          <span className="hidden items-center gap-2 group-focus-visible/gen:inline-flex group-hover/gen:inline-flex">
            <CircleStop />
            Stop
          </span>
        </>
      )}
      <Count />
    </Button>
  );
}

/** The fill behind the button. Subscribes to the steps ended and counted. */
function Fill() {
  const done = useSeeds(doneOf);
  const total = useSeeds(totalOf);

  return (
    <span
      aria-hidden
      className="-z-1 absolute inset-y-0 left-0 bg-primary-hover transition-[width] duration-(--duration-slow) ease-out"
      style={{ width: `${(done / total) * 100}%` }}
    />
  );
}

/** The step the job is on. Subscribes to the newest step's name. */
function Now() {
  const now = useSeeds((s) => {
    const last = s.steps?.rows.at(-1);
    return last ? `${stepName(last.step)}…` : "Starting…";
  });

  return (
    <span className="inline-flex items-center gap-2 group-focus-visible/gen:hidden group-hover/gen:hidden">
      <Loader2 className="animate-spin" />
      {now}
    </span>
  );
}

/** The step's number of the steps counted. Subscribes to both. */
function Count() {
  const done = useSeeds(doneOf);
  const total = useSeeds(totalOf);

  return (
    <span className="ml-auto font-[450] tabular-nums opacity-80">
      {Math.min(done + 1, total)} / {total}
    </span>
  );
}
