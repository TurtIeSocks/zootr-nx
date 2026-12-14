import { Lock } from "lucide-react";
import { useState } from "react";
import type { RunRow } from "@/bindings";
import { GhostButton } from "@/components/buttons/ghost";
import { Button } from "@/components/ui/button";
import { BuildOverview, useRunSource } from "@/features/generate";
import { NewRunDialog } from "@/features/runs";
import { dayOf } from "@/lib/format";

/** "today", or "on Dec 6". */
const dated = (day: string) => (day === "today" ? day : `on ${day}`);

/** A started run's settings, in one row: where they came from and when
 * they locked, View to read them in place, and a new playthrough that
 * starts from them. */
export function SettingsLocked({ row }: { row: RunRow }) {
  // biome-ignore lint/plugin: the toggle writes it, and it picks the panel and the toggle's own words.
  const [open, setOpen] = useState(false);
  // biome-ignore lint/plugin: the button opens the dialog and the dialog closes itself, so both write the one flag.
  const [creating, setCreating] = useState(false);

  const started = row.run.started;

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
        <GhostButton aria-expanded={open} onClick={() => setOpen((o) => !o)}>
          {open ? "Hide" : "View"}
        </GhostButton>
        <Button variant="secondary" size="sm" onClick={() => setCreating(true)}>
          New playthrough with these
        </Button>
      </div>
      {open && (
        <div className="border-line border-t p-4">
          <BuildOverview row={row} />
        </div>
      )}
      <NewRunDialog
        open={creating}
        onClose={() => setCreating(false)}
        from={row.run.id}
      />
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
