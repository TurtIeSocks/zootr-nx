import { Spinner } from "@/components/load-gate";

/** A spinner over a preview while the game's files are read. */
export function Loading({ label }: { label: string }) {
  return (
    <div
      role="status"
      aria-label={label}
      className="pointer-events-none absolute inset-0 grid place-items-center"
    >
      <Spinner className="size-6" />
    </div>
  );
}

/** Said over a preview the app couldn't draw. */
export function DrawFailed({ what }: { what: string }) {
  return (
    <p className="absolute inset-0 grid place-items-center p-4 text-center text-ink-muted text-sm">
      This {what} couldn't be drawn
    </p>
  );
}
