import { Copy, Globe, Info, TriangleAlert } from "lucide-react";
import type { RunRow } from "@/bindings";
import { GhostButton } from "@/components/buttons/ghost";
import { Callout, ErrorWords } from "@/components/callout";
import { DriftReview } from "@/components/drift-review";
import { InlineEdit } from "@/components/inline-edit";
import { Meter } from "@/components/meter";
import { SeedIcons } from "@/components/seed-icons";
import { Tip } from "@/components/tip";
import { Badge } from "@/components/ui/badge";
import { GenerateSteps, PlayButton } from "@/features/generate";
import { RunMenu } from "@/features/runs";
import { count, dayOf, shuffled } from "@/lib/format";
import { RequestProvider } from "@/lib/request-provider";
import { playedAgo, STATE_LABELS } from "@/lib/runs";
import { useCopied } from "@/lib/use-copied";
import { BuiltBy } from "@/routes/play/built-by";
import { ExtrasBadges } from "@/routes/play/extras-badges";
import { GenerateButton } from "@/routes/play/generate-button";
import { HookOffNote } from "@/routes/play/hook-off-note";
import { RescueNote } from "@/routes/play/rescue-note";
import { useRunDrift } from "@/routes/play/run-drift";
import { RunSteps } from "@/routes/play/run-steps";
import { ShareSplit } from "@/routes/play/share-split";
import { SlotPicker } from "@/routes/play/slot-picker";
import { updateRun } from "@/stores/runs";
import { useSeeds } from "@/stores/seeds";
import { usePlayingRun } from "@/stores/tracked";

/** The run's hero, at the top of its Play page: what it is, where it
 * stands and what to do next. Its Play button's request fails under it. */
export function RunHero({ row }: { row: RunRow }) {
  const { run, seed } = row;
  const played = row.state === "started" ? playedAgo(row) : undefined;

  return (
    <RequestProvider>
      <section className="flex shrink-0 flex-col gap-5 rounded-xl border border-line bg-surface p-6 shadow-sm">
        <div className="flex flex-wrap items-start gap-4">
          <div className="min-w-0 flex-1">
            <div className="flex h-5 items-center gap-2">
              <p className="type-overline">
                {[STATE_LABELS[row.state], played].filter(Boolean).join(" · ")}
              </p>
              {run.kind.type === "ap" && !seed && (
                <Badge variant="ap">
                  <Globe />
                  Archipelago
                </Badge>
              )}
              {seed && <ExtrasBadges entry={seed} />}
              <PlayingBadge row={row} />
            </div>
            <InlineEdit
              as="h2"
              label="Name"
              required
              value={run.name}
              className="type-display-lg mt-1.5"
              onSave={(name) =>
                updateRun(run.id, name, run.note ?? "", run.target)
              }
            />
            <InlineEdit
              multiline
              label="Description"
              empty="Add a description"
              value={run.note ?? ""}
              className="mt-1 max-w-[60ch] text-[14px] text-ink-muted leading-5"
              onSave={(note) => updateRun(run.id, run.name, note, run.target)}
            />
            {/* The line under the description: the target and when it was made,
                or once there's a seed, its glyphs and share code, then the
                target. The target's name already carries its version. */}
            <div className="mt-3 flex flex-wrap items-center gap-x-3 gap-y-2 text-[13px] text-ink-muted">
              {seed ? (
                <>
                  <SeedIcons icons={seed.icons} />
                  <ShareChip code={seed.share} />
                  <span>{run.target}</span>
                  <BuiltBy row={row} />
                  {row.state === "started" && <SlotPicker row={row} />}
                </>
              ) : (
                <>
                  <span>{run.target}</span>
                  <span aria-hidden>·</span>
                  <span>{created(row)}</span>
                </>
              )}
            </div>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            {/* The actions the run's state offers: Generate while it has no
                seed, Generate again beside Play once it has one, and Continue
                after its start. */}
            {row.state === "started" ? (
              <PlayButton row={row} label="Continue" />
            ) : (
              <>
                <GenerateButton row={row} again={row.state === "ready"} />
                {row.state === "ready" && <PlayButton row={row} />}
              </>
            )}
            <ShareSplit row={row} />
            <RunMenu row={row} moves />
          </div>
        </div>
        <DriftNote row={row} />
        {/* The hero's foot: the steps and, on the right, what's next for a
            run with no seed or how much its seed shuffled. A started run's is
            only a launch's steps while it runs, so they show here and not in
            a toast. */}
        {row.state === "started" ? (
          <GenerateSteps run={row.run.id} done={false} />
        ) : (
          <div className="flex flex-wrap items-center justify-between gap-4 border-line border-t pt-4">
            <RunSteps row={row} />
            {seed ? (
              <Meter value={shuffled(seed).value} max={seed.chests}>
                {shuffled(seed).text}
              </Meter>
            ) : (
              <span className="text-[12.5px] text-ink-muted">
                Settings stay open until you first play
              </span>
            )}
          </div>
        )}
        <Notes row={row} />
      </section>
    </RequestProvider>
  );
}

/** Says the run is the one playing, and nothing otherwise. Subscribes to
 * whether the game runs it. */
function PlayingBadge({ row }: { row: RunRow }) {
  const playing = usePlayingRun(row);

  return playing ? <Badge variant="green">Playing</Badge> : null;
}

/** When run `row` was made: "Created today at 7:12 PM". */
function created({ run }: RunRow) {
  const time = new Date(run.created * 1000).toLocaleTimeString(undefined, {
    timeStyle: "short",
  });
  return `Created ${dayOf(run.created)} at ${time}`;
}

/** The seed's share code as a chip that copies it on a click. */
function ShareChip({ code }: { code: string }) {
  const { copied, copy } = useCopied();

  return (
    <Tip tip={copied ? "Copied" : "Copy the share code"}>
      <button
        type="button"
        aria-label="Copy the share code"
        className="inline-flex h-6 max-w-[160px] cursor-pointer items-center gap-1.5 rounded-sm bg-surface-sunken px-2 font-mono text-[12px] text-ink-muted hover:text-ink"
        onClick={() => void copy("share", code)}
      >
        <span className="truncate">{code}</span>
        <Copy className="size-3 shrink-0 text-ink-faint" />
      </button>
    </Tip>
  );
}

/** A ready run's settings changed since its seed: Play uses the seed as it
 * is. Nothing shows while they match. */
function DriftNote({ row }: { row: RunRow }) {
  const drift = useRunDrift(row);

  const n = drift.changes.length + drift.panes.length;

  if (row.state !== "ready" || n === 0) return null;

  return (
    <div className="flex items-center gap-2.5 rounded-md bg-gold-soft py-2.5 pr-2.5 pl-3 text-[13px] text-gold-ink">
      <Info className="size-4 shrink-0" />
      <span className="flex-1">
        <b className="font-semibold">{count(n, "setting")} changed</b> since
        this seed. Play uses the seed as it is; generate again to use them.
      </span>
      <DriftReview drift={drift}>
        <GhostButton className="shrink-0 text-gold-ink hover:bg-gold-ink/10 hover:text-gold-ink">
          Review
        </GhostButton>
      </DriftReview>
    </div>
  );
}

/** What the run's seed and its target say, in notes under the card: the
 * target's crashed hook, the seed's black screen rescues, and a mod folder
 * or a build the history doesn't know. */
function Notes({ row }: { row: RunRow }) {
  const target = row.run.target;

  const found = useSeeds((s) =>
    s.status.targets.some((t) => t.name === target),
  );
  const foreign = useSeeds(
    (s) => s.status.targets.find((t) => t.name === target)?.foreign,
  );
  const build = useSeeds(
    (s) => s.status.targets.find((t) => t.name === target)?.build?.text,
  );
  const hookOff = useSeeds(
    (s) => s.status.targets.find((t) => t.name === target)?.hook_off,
  );

  const texts = [...new Set([foreign, build].filter((t): t is string => !!t))];

  return (
    <>
      {hookOff && found && <HookOffNote name={target} />}
      {row.seed?.rescues.map((r) => (
        <RescueNote key={r.time} rescue={r} />
      ))}
      {texts.map((text) => (
        <Callout key={text} tone="gold" icon={TriangleAlert}>
          <ErrorWords text={text} />
        </Callout>
      ))}
    </>
  );
}
