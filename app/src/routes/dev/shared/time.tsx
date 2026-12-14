import { since, useNow } from "@/routes/dev/time";

/** How long ago `at` was, ticking. */
export function Ago({ at }: { at: number }) {
  const now = useNow();

  return (
    <span className="shrink-0 text-ink-faint tabular-nums">
      {since(at, Math.max(now, at))}
    </span>
  );
}
