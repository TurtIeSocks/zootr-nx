import { useEffect, useMemo, useState } from "react";
import { events, type Timeline as Loaded, type Moment } from "@/bindings";
import { InlineError } from "@/components/callout";
import { Disclosure } from "@/components/disclosure";
import { Loading } from "@/components/load-gate";
import { NoSeed } from "@/components/no-seed";
import { WhilePlaying } from "@/components/not-playing";
import { PanelPage } from "@/components/page-header";
import { SwitchField } from "@/components/toggle-field";
import { count, nameOf } from "@/lib/format";
import { elapsed, lay, loadTimeline } from "@/lib/timeline/layout";
import { useLoad } from "@/lib/use-load";
import { MomentList } from "@/routes/timeline/moment-list";
import { MomentRow } from "@/routes/timeline/moment-row";
import { NothingYet } from "@/routes/timeline/nothing-yet";
import { useChecks } from "@/stores/checks";
import { useRoute } from "@/stores/route";
import { useSeeds } from "@/stores/seeds";
import { useRunSeed } from "@/stores/tracked";
import { useUi } from "@/stores/ui";

/** Which seed's timeline to load, and counts that move when its checks
 * and area loads do, so the page loads again as the installed seed's
 * grows. */
interface Key {
  id: number;
  done: number;
  visits: number;
}

/** The Timeline page: the open run's checks and area loads in the order
 * they happened, while it plays. Outside a run, the installed seed's. */
export function Timeline() {
  const run = useRoute((s) => s.run);

  const seed = useRunSeed();

  if (run === null) return <OutsideRun />;

  if (seed === undefined) return <NoSeed />;

  return (
    <WhilePlaying>
      <SeedTimeline id={seed} live />
    </WhilePlaying>
  );
}

/** The timeline outside a run: the installed seed's. */
function OutsideRun() {
  const id = useSeeds((s) => s.history.installed?.id);

  return id === undefined ? <NoSeed /> : <SeedTimeline id={id} live />;
}

/** Props for {@link SeedTimeline}. */
interface SeedTimelineProps {
  id: number;
  /** It's the installed seed, which grows as checks come in. */
  live: boolean;
}

/** Seed `id`'s timeline, loaded again as the installed seed's checks and
 * area loads move. */
function SeedTimeline({ id, live }: SeedTimelineProps) {
  // biome-ignore lint/plugin/subscriptionLands: the bar's summary and the page's body both read this one load, siblings that meet here
  const loaded = useTimeline(id, live);

  return (
    <PanelPage
      bar={
        <>
          <Summary
            id={live ? undefined : id}
            timeline={loaded.status === "ok" ? loaded.data : undefined}
          />
          <AreasSwitch />
        </>
      }
    >
      {loaded.status === "loading" && <Loading />}
      {loaded.status === "error" && (
        <InlineError error={loaded.error} className="px-4 py-3" />
      )}
      {loaded.status === "ok" && <Moments timeline={loaded.data} />}
    </PanelPage>
  );
}

/** Seed `id`'s timeline as loaded, loaded again while `live` as its checks
 * and area loads move. */
function useTimeline(id: number, live: boolean) {
  const done = useChecks((s) => s.done);

  const visits = useVisits(live);

  const n = live ? done : 0;

  const key = useMemo<Key>(() => ({ id, done: n, visits }), [id, n, visits]);

  return useLoad(loadTimeline, key, true);
}

/** Props for {@link Summary}. */
interface SummaryProps {
  /** The seed to name, when it isn't the one being played. */
  id?: number;
  timeline?: Loaded;
}

/** How many checks the timeline holds and how long it ran, after the
 * seed's name when it's given. Subscribes to whether area loads show,
 * which the played time counts. */
function Summary({ id, timeline }: SummaryProps) {
  const areas = useUi((s) => s.timeline.areas);

  const laid = lay(timeline?.moments ?? [], areas);

  return (
    <p className="text-[13px] text-ink-muted">
      {id !== undefined && <SeedName id={id} />}
      {count(laid.checks + (timeline?.untimed.length ?? 0), "check")}
      {laid.rows.length > 0 && ` · ${elapsed(laid.length)} played`}
    </p>
  );
}

/** Seed `id`'s name, or its number when it has none. */
function SeedName({ id }: { id: number }) {
  const name = useSeeds((s) => {
    const entry = s.history.entries.find((e) => e.id === id);
    return entry && (nameOf(entry) || `Seed ${entry.seed}`);
  });

  return name && <span className="text-ink">{name} · </span>;
}

/** Whether area loads show among the checks. */
function AreasSwitch() {
  const [areas, setAreas] = useUi.usePath("timeline.areas");

  return (
    <SwitchField
      id="timeline-areas"
      label="Area loads"
      checked={areas}
      onChange={setAreas}
      className="ml-auto"
    />
  );
}

/** The timeline's lines: the checks with no time folded on top, then each
 * moment in order. */
function Moments({ timeline }: { timeline: Loaded }) {
  const { untimed } = timeline;

  return (
    <div className="min-h-0 flex-1 overflow-auto">
      {untimed.length > 0 && <Untimed moments={untimed} />}
      <NothingYet timeline={timeline} />
      <MomentList timeline={timeline} />
    </div>
  );
}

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
