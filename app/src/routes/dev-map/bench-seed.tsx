import { useBench } from "@/stores/bench";

/** The bench's seed and how long it took to shuffle, small in the bar's
 * corner. It subscribes to both. */
export function BenchSeed() {
  const seed = useBench((s) => s.seed);
  const millis = useBench((s) => s.millis);

  return (
    <span className="ml-auto text-ink-faint text-xs tabular-nums">
      Seed {seed} · {millis} ms
    </span>
  );
}
