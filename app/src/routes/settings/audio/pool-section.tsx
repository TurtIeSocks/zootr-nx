import { useMemo } from "react";
import type { Pool, PoolMode, TrackView } from "@/bindings";
import { Segmented } from "@/components/ui/segmented";
import { POOL_LABELS, poolMode, type ShownPool, setPool } from "@/lib/audio";
import { useBusy } from "@/lib/request";
import { useSaveDraft } from "@/lib/use-save-config";
import { N64Songs } from "@/routes/settings/audio/n64-songs";
import { TrackRow } from "@/routes/settings/audio/track-row";
import type { usePlayer } from "@/routes/settings/audio/use-player";
import { useDraft } from "@/stores/draft";

const POOL_MODES: { id: PoolMode; label: string }[] = [
  { id: "vanilla", label: "Vanilla" },
  { id: "shuffle", label: "Shuffle" },
  { id: "random", label: "Random" },
  { id: "chaos", label: "Chaos" },
];

/** A pool's modes: Chaos is the NPC voices' alone. */
const modesOf = (pool: Pool) =>
  POOL_MODES.filter((m) => m.id !== "chaos" || pool === "npc-voice");

/** What each pool mode does, under the pool's switch. */
const POOL_HINTS: Record<PoolMode, string> = {
  vanilla: "Every track plays its own music.",
  shuffle:
    "The songs trade places: each plays somewhere once. Short ones trade only with songs of a similar length.",
  random:
    "Each track draws any song, repeats allowed. Short ones draw only songs of a similar length.",
  chaos:
    "Each voice keeps all its lines, and each line plays some voice's clip of the same feeling: a laugh is always someone's laugh.",
};

/** Props for {@link PoolSection}. */
interface PoolSectionProps {
  pool: ShownPool;
  /** Name the pool above its mode: the Voices tab stacks three. */
  heading: boolean;
  tracks: TrackView[];
  player: ReturnType<typeof usePlayer> | null;
}

/** One pool: its mode, its tracks, then the N64 songs that join it. */
export function PoolSection({
  pool,
  heading,
  tracks,
  player,
}: PoolSectionProps) {
  const inPool = useMemo(
    () => tracks.filter((t) => t.pool === pool),
    [tracks, pool],
  );

  return (
    <section className="flex flex-col gap-3">
      {heading && (
        <h3 className="font-semibold text-sm">{POOL_LABELS[pool]}</h3>
      )}
      <div className="flex flex-wrap items-center gap-3">
        <span className="font-medium text-sm">Pool mode</span>
        <ModeSwitch pool={pool} />
        <ModeHint pool={pool} />
      </div>
      <ul className="flex flex-col divide-y divide-line">
        {inPool.map((t) => (
          <TrackRow key={t.id} track={t} catalog={tracks} player={player} />
        ))}
      </ul>
      <N64Songs pool={pool} player={player} />
    </section>
  );
}

/** Props for the pool's mode parts. */
interface ModeProps {
  pool: ShownPool;
}

/** The pool's mode switch. Subscribes to the pool's mode and the request. */
function ModeSwitch({ pool }: ModeProps) {
  const mode = useDraft((s) => poolMode(s.config.audio, pool));
  const store = useSaveDraft();
  const busy = useBusy();

  return (
    <Segmented
      options={modesOf(pool)}
      value={mode}
      onValueChange={(m) => store(setPool(pool, m))}
      disabled={busy}
      aria-label={`${POOL_LABELS[pool]} pool mode`}
    />
  );
}

/** What the pool's mode does. Subscribes to the pool's mode. */
function ModeHint({ pool }: ModeProps) {
  const mode = useDraft((s) => poolMode(s.config.audio, pool));

  return <span className="text-ink-muted text-xs">{POOL_HINTS[mode]}</span>;
}
