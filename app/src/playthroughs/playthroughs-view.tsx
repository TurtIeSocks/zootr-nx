import { Plus } from "lucide-react";
import { useMemo, useState } from "react";
import type { RunRow } from "@/bindings";
import { LoadGate } from "@/components/load-gate";
import { Button } from "@/components/ui/button";
import { SetupNote } from "@/onboarding/setup-note";
import { ContinueCard } from "@/playthroughs/continue-card";
import { groupRuns, lastPlayedRun } from "@/playthroughs/groups";
import { NewRunDialog } from "@/playthroughs/new-run-dialog";
import { PlaythroughsEmpty } from "@/playthroughs/playthroughs-empty";
import { type RunProgress, useRunProgress } from "@/playthroughs/progress";
import { RestoreVanilla } from "@/playthroughs/restore-vanilla";
import { PlaythroughRow } from "@/playthroughs/run-row";
import { Page, PageHeader } from "@/shell/page-header";
import { useDevTools } from "@/stores/config";
import { listed, useRuns } from "@/stores/runs";

/** A row with its progress, read where a hook may be called. */
function Row({ row, showTarget }: { row: RunRow; showTarget: boolean }) {
  return (
    <PlaythroughRow
      row={row}
      progress={useRunProgress(row)}
      showTarget={showTarget}
    />
  );
}

/** Continue's card with the progress of its run. */
function Continue({ row }: { row: RunRow }) {
  const progress: RunProgress | undefined = useRunProgress(row);
  return <ContinueCard row={row} progress={progress} />;
}

/** Where the app opens: the run played last to continue, then every run
 * grouped by where it is. With none, what a playthrough is. */
export function PlaythroughsView() {
  const [rows] = useRuns.usePath("rows");
  const [loaded] = useRuns.usePath("loaded");
  const [error] = useRuns.usePath("error");
  const devTools = useDevTools();
  const runs = useMemo(() => listed(rows, devTools), [rows, devTools]);
  const groups = useMemo(() => groupRuns(runs), [runs]);
  const last = useMemo(() => lastPlayedRun(runs), [runs]);
  const showTarget = new Set(runs.map((r) => r.run.target)).size > 1;
  const [creating, setCreating] = useState(false);
  return (
    <Page>
      <SetupNote />
      <LoadGate loaded={loaded} error={error}>
        {runs.length === 0 ? (
          <PlaythroughsEmpty onNew={() => setCreating(true)} />
        ) : (
          <>
            <PageHeader
              title="Playthroughs"
              description="Each one is a seed with its own save"
              actions={
                <>
                  <RestoreVanilla />
                  <Button onClick={() => setCreating(true)}>
                    <Plus />
                    New playthrough
                  </Button>
                </>
              }
            />
            {last && <Continue row={last} />}
            {groups.map((g) => (
              <section key={g.state} className="flex flex-col gap-2">
                <h3 className="mt-2 flex items-baseline gap-2 type-overline">
                  {g.title}
                  <span className="font-normal text-ink-faint text-xs tabular-nums normal-case tracking-normal">
                    {g.rows.length}
                  </span>
                </h3>
                <div className="divide-y divide-line rounded-lg border border-line bg-surface p-1 shadow-xs">
                  {g.rows.map((r) => (
                    <Row key={r.run.id} row={r} showTarget={showTarget} />
                  ))}
                </div>
              </section>
            ))}
          </>
        )}
      </LoadGate>
      <NewRunDialog open={creating} onClose={() => setCreating(false)} />
    </Page>
  );
}
