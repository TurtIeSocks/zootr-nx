import { Lock } from "lucide-react";
import { useEffect } from "react";
import type { RunRow } from "@/bindings";
import { Button } from "@/components/ui/button";
import { useRunSource } from "@/features/generate";
import { dayOf } from "@/lib/format";
import { LockedNewRun } from "@/routes/play/locked-new-run";
import { LockedOverview } from "@/routes/play/locked-overview";
import { LockedView } from "@/routes/play/locked-view";
import { useShell } from "@/stores/shell";

/** "today", or "on Dec 6". */
const dated = (day: string) => (day === "today" ? day : `on ${day}`);

/** A started run's settings, in one row: where they came from and when
 * they locked, View to read them in place, and a new playthrough that
 * starts from them. The view and the dialog close with the row. */
export function SettingsLocked({ row }: { row: RunRow }) {
  const started = row.run.started;

  useEffect(() => () => useShell.setPath("play.play.locked", undefined), []);

  return (
    <section
      aria-label="Settings"
      className="rounded-lg border border-line bg-surface shadow-xs"
    >
      <div className="flex flex-wrap items-center gap-3 p-4">
        <span className="flex size-8 shrink-0 items-center justify-center rounded-md bg-surface-sunken text-ink-muted">
          <Lock className="size-4" />
        </span>
        <div className="min-w-0 flex-1">
          <h2 className="font-semibold text-sm">Settings locked</h2>
          <Source started={started} />
        </div>
        <LockedView />
        <Button
          variant="secondary"
          size="sm"
          onClick={() => useShell.setPath("play.play.locked.creating", true)}
        >
          New playthrough with these
        </Button>
      </div>
      <LockedOverview row={row} />
      <LockedNewRun from={row.run.id} />
    </section>
  );
}

/** The line of where the settings came from and when they locked.
 * Subscribes to the run's source. */
function Source({ started }: { started: number | null | undefined }) {
  const { from, on } = useRunSource();

  return (
    <p className="text-[13px] text-ink-muted">
      {on} on, from {from}
      {started && `, fixed when you first played ${dated(dayOf(started))}`}
    </p>
  );
}
