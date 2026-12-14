import { ArrowRight } from "lucide-react";
import { useMemo } from "react";
import type { Moment } from "@/bindings";
import { GhostButton } from "@/components/buttons/ghost";
import { Card } from "@/components/card";
import { lastPlayed } from "@/features/runs";
import { GotArt } from "@/features/tracker";
import { loadTimeline } from "@/lib/timeline/layout";
import { useLoad } from "@/lib/use-load";
import { useChecks } from "@/stores/checks";
import { go } from "@/stores/shell";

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
  const done = useChecks((s) => s.done);

  const key = useMemo<Key>(() => ({ id: seed, done }), [seed, done]);

  // biome-ignore lint/plugin/subscriptionLands: the note and the list read this one load, and loading it twice would ask for the timeline twice.
  const loaded = useLoad(loadTimeline, key, true);

  const timeline = loaded.status === "ok" ? loaded.data : undefined;
  const finds = timeline
    ? latest([...timeline.untimed, ...timeline.moments])
    : [];

  return (
    <Card
      title="Latest finds"
      action={
        <GhostButton onClick={() => go({ tab: "Timeline" })}>
          Timeline
          <ArrowRight />
        </GhostButton>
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
