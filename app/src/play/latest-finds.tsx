import {
  ArrowRight,
  Backpack,
  ChevronRight,
  ListChecks,
  type LucideIcon,
  MapIcon,
  ScrollText,
} from "lucide-react";
import { useMemo } from "react";
import type { Moment, RunRow } from "@/bindings";
import { isDone, isInLogic } from "@/checks/rows";
import { Card } from "@/components/card";
import { Button } from "@/components/ui/button";
import { GotArt } from "@/items/got-art";
import { useLoad } from "@/lib/use-load";
import { lastPlayed } from "@/playthroughs/row-text";
import type { Tab } from "@/shell/nav";
import { useChecks } from "@/stores/checks";
import { go } from "@/stores/shell";
import { loadTimeline } from "@/timeline/layout";

/** How many finds the card lists. */
const FINDS = 5;

/** Which seed's timeline, and its checks done, so it loads again as they
 * move. */
interface Key {
  id: number;
  done: number;
}

/** A check moment's what. */
type Found = Moment & { what: { kind: "check" } };

/** The last `FINDS` checks of `moments`, newest first. */
const latest = (moments: Moment[]): Found[] =>
  moments
    .filter((m): m is Found => m.what.kind === "check")
    .slice(-FINDS)
    .reverse();

/** The last five things Link found, from the run's timeline. */
export function LatestFinds({ seed }: { seed: number }) {
  const [done] = useChecks.usePath("done");
  const key = useMemo<Key>(() => ({ id: seed, done }), [seed, done]);
  const loaded = useLoad(loadTimeline, key, true);
  const timeline = loaded.status === "ok" ? loaded.data : undefined;
  const finds = timeline
    ? latest([...timeline.untimed, ...timeline.moments])
    : [];
  return (
    <Card
      title="Latest finds"
      action={
        <Button
          variant="ghost"
          size="sm"
          onClick={() => go({ tab: "Timeline" })}
        >
          Timeline
          <ArrowRight />
        </Button>
      }
    >
      {timeline && finds.length === 0 && (
        <p className="px-4 pb-4 text-[13px] text-ink-muted">
          Nothing yet. Finds show here as Link gets them.
        </p>
      )}
      <ul aria-label="Latest finds" className="flex flex-col px-4 pb-3">
        {finds.map(({ time, what }) => (
          <li
            key={what.hash}
            className="flex items-center gap-3 border-line border-t py-2 text-[13px] first:border-t-0"
          >
            <span className="flex size-7 shrink-0 items-center justify-center rounded-md bg-surface-sunken">
              <GotArt got={what.got} />
            </span>
            <span className="min-w-0 flex-1 truncate">
              <b className="font-medium">{what.item_name}</b>
              <span className="text-ink-faint"> · {what.name}</span>
            </span>
            {time !== null && (
              <time className="shrink-0 text-ink-faint text-xs">
                {lastPlayed(time)}
              </time>
            )}
          </li>
        ))}
      </ul>
    </Card>
  );
}

/** Props for {@link Jump}. */
interface JumpProps {
  tab: Tab;
  icon: LucideIcon;
  name: string;
  line: string;
}

/** One shortcut: its icon, its page and a line of what's there. */
function Jump({ tab, icon: Icon, name, line }: JumpProps) {
  return (
    <button
      type="button"
      onClick={() => go({ tab })}
      className="flex flex-1 cursor-pointer items-center gap-3 rounded-md px-3 py-2 text-left transition-colors duration-(--duration-fast) ease-out hover:bg-surface-sunken"
    >
      <span className="flex size-8 shrink-0 items-center justify-center rounded-md bg-primary-soft text-primary-ink">
        <Icon className="size-4" />
      </span>
      <span className="min-w-0 flex-1">
        <b className="block font-semibold text-sm">{name}</b>
        <small className="block truncate text-ink-muted text-xs">{line}</small>
      </span>
      <ChevronRight className="size-4 text-ink-faint" />
    </button>
  );
}

/** The checks line: how many are left and how many logic reaches now, once
 * the run's checks are read. */
function useChecksLine(row: RunRow): string {
  // The line is worked out in the selector, once, and answers a string: a
  // read of the rows that changes no count leaves the card as it was.
  return useChecks((s) => {
    if (s.id === null || String(s.id) !== row.run.seed)
      return "What's left to find";
    const left = s.rows.filter((r) => !isDone(r)).length;
    const logic = s.rows.filter(isInLogic).length;
    return `${left.toLocaleString("en-US")} left · ${logic.toLocaleString("en-US")} in logic now`;
  });
}

/** The run's tracker pages, each with a line of what's there. They repeat
 * the sidebar on purpose: this is a summary to act on. */
export function Shortcuts({ row }: { row: RunRow }) {
  return (
    <Card className="flex flex-col p-2">
      <nav aria-label="Jump to" className="flex flex-1 flex-col">
        <Jump
          tab="Checks"
          icon={ListChecks}
          name="Checks"
          line={useChecksLine(row)}
        />
        <Jump
          tab="Map"
          icon={MapIcon}
          name="Map"
          line="Where the open checks are"
        />
        <Jump
          tab="Items"
          icon={Backpack}
          name="Items"
          line="What Link carries"
        />
        <Jump
          tab="Spoiler"
          icon={ScrollText}
          name="Spoiler log"
          line="Hidden until you open it"
        />
      </nav>
    </Card>
  );
}
