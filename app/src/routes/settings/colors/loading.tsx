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
