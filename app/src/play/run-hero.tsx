import { Globe, TriangleAlert } from "lucide-react";
import type { RunRow } from "@/bindings";
import { Callout, ErrorWords } from "@/components/callout";
import { InlineEdit } from "@/components/inline-edit";
import { Meter } from "@/components/meter";
import { SeedIcons } from "@/components/seed-icons";
import { Badge } from "@/components/ui/badge";
import { shuffled } from "@/lib/format";
import { RequestProvider } from "@/lib/request-provider";
import { isPlaying, playedAgo, STATE_LABELS, versionOf } from "@/lib/runs";
import { summaryParts } from "@/lib/settings";
import { generateKey } from "@/play/generate";
import { GenerateButton } from "@/play/generate-button";
import { HookOffNote } from "@/play/hook-off-note";
import { PlayButton } from "@/play/play-button";
import { RescueNote } from "@/play/rescue-note";
import { ExtrasBadges } from "@/play/seed";
import { SeedInput } from "@/play/seed-input";
import { RunMenu } from "@/playthroughs/run-menu";
import { useConfig } from "@/stores/config";
import { updateRun } from "@/stores/runs";
import { useSeeds } from "@/stores/seeds";

/** Whether the run's card offers a seed to type: a standard run's seed is
 * made on the card, while it hasn't started. An Archipelago run builds from
 * its slot file. */
const seeds = ({ run, state }: RunRow) =>
  run.kind.type === "standard" && state !== "started";

/** The actions the run's state offers: the seed box and Generate while it
 * has no seed, Generate Again beside Play once it has one, and Play alone
 * after its start. */
function Actions({ row }: { row: RunRow }) {
  return (
    <>
      {seeds(row) && <SeedInput />}
      {row.state !== "started" && (
        <GenerateButton row={row} again={row.state === "ready"} />
      )}
      {row.state !== "new" && <PlayButton row={row} />}
    </>
  );
}

/** What the run's seed and its target say, in notes under the card: the
 * target's crashed hook, the seed's black screen rescues, and a mod folder
 * or a build the history doesn't know. */
function Notes({ row }: { row: RunRow }) {
  const [targets] = useSeeds.usePath("status.targets");
  const status = targets.find((t) => t.name === row.run.target);
  const build = status?.build?.text;
  const texts = [
    ...new Set([status?.foreign, build].filter((t): t is string => !!t)),
  ];
  return (
    <>
      {status?.hook_off && <HookOffNote name={status.name} />}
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

/** The run's card, at the top of its Play page: what it is, where it
 * stands and what to do next. Its Play button's request fails under it. */
export function RunHero({ row }: { row: RunRow }) {
  const [schema] = useConfig.usePath("schema");
  const [targets] = useConfig.usePath("config.targets");
  const [status] = useSeeds.usePath("status.targets");
  const { run, seed } = row;
  const version = versionOf(row, targets);
  const played = playedAgo(row);
  return (
    <RequestProvider>
      {/* ⌘↵ generates from anywhere on the card, where a seed is typed. */}
      {/* biome-ignore lint/a11y/noStaticElementInteractions: keys bubble up from its controls */}
      <section
        className="flex shrink-0 flex-col gap-5 rounded-xl border border-line bg-surface p-6 shadow-sm"
        onKeyDown={seeds(row) ? generateKey : undefined}
      >
        <div className="flex flex-wrap items-center gap-4">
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
              {isPlaying(row, status) && <Badge variant="green">Playing</Badge>}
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
              className="mt-1 text-[13px] text-ink-muted"
              onSave={(note) => updateRun(run.id, run.name, note, run.target)}
            />
            <div className="mt-3 flex flex-wrap items-center gap-x-3 gap-y-2 text-[13px] text-ink-muted">
              <span>{[run.target, version].filter(Boolean).join(" ")}</span>
              {seed && <SeedIcons icons={seed.icons} />}
            </div>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <Actions row={row} />
            <RunMenu row={row} moves />
          </div>
        </div>
        {seed && (
          <div className="flex flex-wrap items-center justify-between gap-4 border-line border-t pt-4">
            <div className="flex flex-wrap gap-1.5">
              {summaryParts(schema, seed.settings).map((s) => (
                <Badge key={s}>{s}</Badge>
              ))}
            </div>
            <Meter value={shuffled(seed).value} max={seed.chests}>
              {shuffled(seed).text}
            </Meter>
          </div>
        )}
        <Notes row={row} />
      </section>
    </RequestProvider>
  );
}
