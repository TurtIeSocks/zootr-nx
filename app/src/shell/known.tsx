import { useReport } from "@/stores/report";

/** What the app already saw, when it saw anything. */
export function Known() {
  const known = useReport((s) => s.known);

  if (known === "") return null;

  return (
    <div className="flex flex-col gap-1.5">
      <p className="text-[13px] text-ink-muted">
        What the app already saw, which goes in its own field on the issue:
      </p>
      <pre className="max-h-28 overflow-auto whitespace-pre-wrap rounded-md bg-surface px-3 py-2 font-mono text-[12px] text-ink-muted">
        {known}
      </pre>
    </div>
  );
}
