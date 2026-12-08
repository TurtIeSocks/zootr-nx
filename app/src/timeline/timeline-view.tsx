import { ArrowRight } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { commands, events, type Moment } from "@/bindings";
import { InlineError } from "@/components/callout";
import { Disclosure } from "@/components/disclosure";
import { Loading } from "@/components/load-gate";
import { NoSeed } from "@/components/no-seed";
import { WhilePlaying } from "@/components/not-playing";
import { SwitchField } from "@/components/toggle-field";
import { GotArt } from "@/items/got-art";
import { call } from "@/lib/api";
import { count, nameOf } from "@/lib/format";
import { useLoad } from "@/lib/use-load";
import { cn } from "@/lib/utils";
import { PanelPage } from "@/shell/page-header";
import { useChecks } from "@/stores/checks";
import { useRoute } from "@/stores/route";
import { useSeeds } from "@/stores/seeds";
import { useShell } from "@/stores/shell";
import { useRunSeed } from "@/stores/tracked";
import { useUi } from "@/stores/ui";
import { elapsed, type Line, lay, span } from "@/timeline/layout";

/** Which seed's timeline to load, and counts that move when its checks
 * and area loads do, so the page loads again as the installed seed's
 * grows. */
interface Key {
  id: number;
  done: number;
  visits: number;
}

/** Loads a seed's timeline. */
const loadTimeline = ({ id }: Key) => call(commands.timeline(id));

/** The Timeline page: the open run's checks and area loads in the order
 * they happened, while it plays. Outside a run, the installed seed's or
 * the one History opened it on. */
export function TimelineView() {
  const run = useRoute((s) => s.run);
  const seed = useRunSeed();
  if (run === null) return <OutsideRun />;
  if (seed === undefined) return <NoSeed />;
  return (
    <WhilePlaying>
      <Timeline id={seed} live />
    </WhilePlaying>
  );
}

/** The timeline outside a run: the seed History opened it on, else the
 * installed one. */
function OutsideRun() {
  const [shown] = useShell.usePath("timeline");
  const installed = useSeeds((s) => s.history.installed?.id);
  const id = shown ?? installed;
  return id === undefined ? (
    <NoSeed />
  ) : (
    <Timeline id={id} live={id === installed} />
  );
}

/** Props for {@link Timeline}. */
interface TimelineProps {
  id: number;
  /** It's the installed seed, which grows as checks come in. */
  live: boolean;
}

/** Seed `id`'s timeline, loaded again as the installed seed's checks and
 * area loads move. */
function Timeline({ id, live }: TimelineProps) {
  const [done] = useChecks.usePath("done");
  const visits = useVisits(live);
  const n = live ? done : 0;
  const key = useMemo(() => ({ id, done: n, visits }), [id, n, visits]);
  const loaded = useLoad(loadTimeline, key, true);
  const [areas, setAreas] = useUi.usePath("timeline.areas");
  const name = useSeeds((s) => {
    const entry = s.history.entries.find((e) => e.id === id);
    return entry && (nameOf(entry) || `Seed ${entry.seed}`);
  });
  const timeline = loaded.status === "ok" ? loaded.data : undefined;
  const laid = lay(timeline?.moments ?? [], areas);
  const untimed = timeline?.untimed ?? [];
  const checks = laid.checks + untimed.length;
  return (
    <PanelPage
      bar={
        <>
          <p className="text-[13px] text-ink-muted">
            {!live && name && <span className="text-ink">{name} · </span>}
            {count(checks, "check")}
            {laid.rows.length > 0 && ` · ${elapsed(laid.length)} played`}
          </p>
          <SwitchField
            id="timeline-areas"
            label="Area loads"
            checked={areas}
            onChange={setAreas}
            className="ml-auto"
          />
        </>
      }
    >
      {loaded.status === "loading" && <Loading />}
      {loaded.status === "error" && (
        <InlineError error={loaded.error} className="px-4 py-3" />
      )}
      {timeline && (
        <div className="min-h-0 flex-1 overflow-auto">
          {untimed.length > 0 && <Untimed moments={untimed} />}
          {laid.rows.length === 0 && untimed.length === 0 && (
            <p className="px-4 py-8 text-center text-[13px] text-ink-muted">
              Nothing yet. Checks show here as Link gets them.
            </p>
          )}
          <ol className="divide-y divide-line">
            {laid.rows.map((line) => (
              <li key={lineKey(line)}>
                <Row line={line} />
              </li>
            ))}
          </ol>
        </div>
      )}
    </PanelPage>
  );
}

/** A line's key: a break by its time, a moment by what it was and when. */
const lineKey = (line: Line) =>
  line.kind === "break"
    ? line.key
    : `${line.moment.time} ${line.moment.what.kind === "check" ? line.moment.what.hash : line.moment.what.area_name}`;

/** Props for {@link Untimed}. */
interface UntimedProps {
  moments: Moment[];
}

/** How many area loads the app has kept since the page opened, while
 * `live`: the page loads again on each. */
function useVisits(live: boolean) {
  const [visits, setVisits] = useState(0);
  useEffect(() => {
    if (!live) return;
    const unlisten = events.visitEvent.listen(() => setVisits((n) => n + 1));
    return () => {
      void unlisten.then((stop) => stop());
    };
  }, [live]);
  return visits;
}

/** The checks with no time, folded above the list. */
function Untimed({ moments }: UntimedProps) {
  const [open, setOpen] = useState(false);
  return (
    <div className="border-line border-b p-3">
      <Disclosure
        title={`Before tracking (${moments.length})`}
        description="Done before the app watched, or while it was closed"
        open={open}
        onOpenChange={setOpen}
      >
        <ol>
          {moments.map((m) => (
            <li key={m.what.kind === "check" ? m.what.hash : m.what.area_name}>
              <MomentRow moment={m} />
            </li>
          ))}
        </ol>
      </Disclosure>
    </div>
  );
}

/** One line: a break's divider, or a moment. */
function Row({ line }: { line: Line }) {
  if (line.kind === "break") {
    return (
      <div className="flex items-center gap-3 px-5 py-3 text-ink-faint text-xs">
        <hr className="flex-1 border-line" />
        <span>Break, {span(line.seconds)}</span>
        <hr className="flex-1 border-line" />
      </div>
    );
  }
  return <MomentRow moment={line.moment} elapsed={line.elapsed} />;
}

/** The time a check or load happened, on the clock. */
const clock = (seconds: number) =>
  new Date(seconds * 1000).toLocaleTimeString(undefined, {
    timeStyle: "medium",
  });

/** Props for {@link MomentRow}. */
interface MomentRowProps {
  moment: Moment;
  /** Seconds since the run's first moment. Left out for a check with no
   * time. */
  elapsed?: number;
}

/** A check, with the art of what it gave and where on a second line, or
 * an area load, muted. The clock and the time since the start each get a
 * column of their own, so neither wraps. */
function MomentRow({ moment, elapsed: since }: MomentRowProps) {
  const { time, what } = moment;
  const area = what.kind === "area";
  return (
    <div
      className={cn(
        "grid grid-cols-[6rem_4.5rem_minmax(0,1fr)] items-center gap-x-4 px-5",
        area ? "py-2.5" : "py-3.5",
      )}
    >
      <span className="whitespace-nowrap font-mono text-ink-faint text-xs tabular-nums">
        {time !== null && clock(time)}
      </span>
      <span className="whitespace-nowrap font-mono text-ink-muted text-xs tabular-nums">
        {since !== undefined && elapsed(since)}
      </span>
      <div className="flex min-w-0 items-center gap-3">
        <span className="flex size-8 shrink-0 items-center justify-center">
          {what.kind === "check" ? (
            <GotArt got={what.got} />
          ) : (
            <ArrowRight aria-hidden className="size-4 text-ink-faint" />
          )}
        </span>
        {what.kind === "check" ? (
          <div className="min-w-0">
            <p className="truncate font-medium text-sm">{what.item_name}</p>
            <p className="truncate text-ink-muted text-xs">
              {what.name} · {what.area_name}
            </p>
          </div>
        ) : (
          <span className="min-w-0 truncate text-[13px] text-ink-muted">
            {what.area_name}
            {what.age && ` (${what.age.toLowerCase()})`}
          </span>
        )}
      </div>
    </div>
  );
}
