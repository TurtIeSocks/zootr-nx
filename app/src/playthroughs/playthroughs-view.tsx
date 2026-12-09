import { Plus } from "lucide-react";
import { useMemo, useState } from "react";
import { LoadGate } from "@/components/load-gate";
import { cn } from "@/lib/utils";
import { SetupNote } from "@/onboarding/setup-note";
import { NewRunDialog } from "@/playthroughs/new-run-dialog";
import { RunCard } from "@/playthroughs/run-card";
import { Page, PageHeader } from "@/shell/page-header";
import { useDevTools } from "@/stores/config";
import { listed, useRuns } from "@/stores/runs";

/** The card that opens the creation dialog. */
function NewCard({ big, onClick }: { big: boolean; onClick: () => void }) {
  return (
    <button
      type="button"
      onClick={onClick}
      className={cn(
        "flex cursor-pointer flex-col items-center justify-center gap-2 rounded-lg border-[1.5px] border-control-border border-dashed bg-surface-sunken font-medium text-[13px] text-ink-muted transition-colors duration-(--duration-fast) ease-out hover:border-ink-muted hover:text-ink",
        big ? "h-64 w-full" : "aspect-square",
      )}
    >
      <Plus aria-hidden className="size-6" />
      New Playthrough
    </button>
  );
}

/** Where the app opens: a New Playthrough card, then a card for each run,
 * the most recently played first. */
export function PlaythroughsView() {
  const [rows] = useRuns.usePath("rows");
  const [loaded] = useRuns.usePath("loaded");
  const [error] = useRuns.usePath("error");
  const devTools = useDevTools();
  const runs = useMemo(() => listed(rows, devTools), [rows, devTools]);
  const [creating, setCreating] = useState(false);
  return (
    <Page>
      <PageHeader title="Playthroughs" />
      <SetupNote />
      <LoadGate loaded={loaded} error={error}>
        {runs.length === 0 ? (
          <div className="flex flex-col gap-3">
            <NewCard big onClick={() => setCreating(true)} />
            <p className="text-center text-[13px] text-ink-muted">
              A playthrough is a seed with its own save.
            </p>
          </div>
        ) : (
          <div className="grid grid-cols-[repeat(auto-fill,minmax(200px,1fr))] gap-4">
            <NewCard big={false} onClick={() => setCreating(true)} />
            {runs.map((r) => (
              <RunCard key={r.run.id} row={r} />
            ))}
          </div>
        )}
      </LoadGate>
      <NewRunDialog open={creating} onClose={() => setCreating(false)} />
    </Page>
  );
}
