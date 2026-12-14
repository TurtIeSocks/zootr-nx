import { Play, Sparkles } from "lucide-react";
import type { CSSProperties } from "react";
import type { RunState } from "@/bindings";
import { cn } from "@/lib/utils";

/** How big a mark is: a row's (36px), the sidebar's (32px) or Continue's
 * (64px, its ring only). */
export type MarkSize = "sm" | "md" | "lg";

const SIZES: Record<MarkSize, { box: string; inset: string; text: string }> = {
  sm: { box: "size-8", inset: "before:inset-[3.5px]", text: "text-[10px]" },
  md: { box: "size-9", inset: "before:inset-1", text: "text-[10.5px]" },
  lg: {
    box: "size-16",
    inset: "before:inset-1.5",
    text: "text-sm text-ink",
  },
};

/** Props for {@link ProgressRing}. */
interface ProgressRingProps {
  /** Checks found, out of `total`. */
  found: number;
  total: number;
  size?: MarkSize;
  /** Adds "%" after the number (Continue's ring does). */
  percent?: boolean;
}

/** A playthrough's checks at a glance: a ring filled to the share found,
 * with that share inside it. */
export function ProgressRing({
  found,
  total,
  size = "md",
  percent = false,
}: ProgressRingProps) {
  const share =
    total > 0 ? Math.round((Math.min(found, total) / total) * 100) : 0;
  const s = SIZES[size];

  return (
    <span
      role="img"
      aria-label={`${found} of ${total} checks`}
      style={{ "--p": share } as CSSProperties}
      className={cn(
        "relative grid shrink-0 place-items-center rounded-full bg-[conic-gradient(var(--primary)_calc(var(--p)*1%),var(--surface-sunken)_0)] font-semibold text-ink-muted tabular-nums before:absolute before:rounded-full before:bg-surface before:content-['']",
        s.box,
        s.inset,
        s.text,
      )}
    >
      <span className="relative">
        {share}
        {percent && "%"}
      </span>
    </span>
  );
}

/** Props for {@link RunMark}. */
interface RunMarkProps {
  state: RunState;
  /** Checks found and their total, from the run's save. A started run
   * without it shows the ready mark. */
  progress?: { found: number; total: number };
  size?: Exclude<MarkSize, "lg">;
}

/** A playthrough's mark: its progress ring once started, a `play` circle
 * when ready, a dashed circle with `sparkles` with no seed yet. */
export function RunMark({ state, progress, size = "md" }: RunMarkProps) {
  if (state === "started" && progress)
    return <ProgressRing {...progress} size={size} />;

  const box = SIZES[size].box;
  const icon = "size-4";

  if (state === "new")
    return (
      <span
        aria-hidden
        className={cn(
          "grid shrink-0 place-items-center rounded-full border-[1.5px] border-line-strong border-dashed text-ink-faint",
          box,
        )}
      >
        <Sparkles className={icon} />
      </span>
    );

  return (
    <span
      aria-hidden
      className={cn(
        "grid shrink-0 place-items-center rounded-full bg-primary-soft text-primary-ink",
        box,
      )}
    >
      <Play className={icon} />
    </span>
  );
}
