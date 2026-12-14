import type { LiveStatus } from "@/bindings";
import { cn } from "@/lib/utils";

/** Props for {@link Ping}. */
interface PingProps {
  className: string;
}

/** A pulsing ring behind a dot, for things that are live. */
export function Ping({ className }: PingProps) {
  return (
    <span
      aria-hidden
      className={cn("absolute inset-0 rounded-full opacity-35", className)}
    />
  );
}

/** Props for {@link LiveDot}. */
interface LiveDotProps {
  state: LiveStatus["state"];
}

/** The Live item's dot: pulsing red while recording, a hollow ring while it
 * waits for the game. */
export function LiveDot({ state }: LiveDotProps) {
  if (state !== "Recording")
    return (
      <span
        className="size-2 shrink-0 rounded-full shadow-[inset_0_0_0_1.5px_var(--ink-faint)]"
        role="img"
        aria-label="waiting"
      />
    );

  return (
    <span
      className="relative size-2 shrink-0 rounded-full bg-danger"
      role="img"
      aria-label="recording"
    >
      <Ping className="animate-ping-rec bg-danger opacity-100" />
    </span>
  );
}
