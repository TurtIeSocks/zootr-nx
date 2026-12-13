import { Plus } from "lucide-react";
import { useMemo, useState } from "react";
import type { RunRow } from "@/bindings";
import { LoadGate } from "@/components/load-gate";
import { Page, PageHeader } from "@/components/page-header";
import { Button } from "@/components/ui/button";
import { SetupNote } from "@/features/onboarding";
import {
  NewRunDialog,
  type RunProgress,
  useRunProgress,
} from "@/features/runs";
import { ContinueCard } from "@/routes/playthroughs/continue-card";
import { groupRuns, lastPlayedRun } from "@/routes/playthroughs/groups";
import { PlaythroughRow } from "@/routes/playthroughs/playthrough-row";
import { PlaythroughsEmpty } from "@/routes/playthroughs/playthroughs-empty";
import { RestoreVanilla } from "@/routes/playthroughs/restore-vanilla";
import { useDevTools } from "@/stores/config";
import { listed, useRuns } from "@/stores/runs";

/** Where the app opens: the run played last to continue, then every run
 * grouped by where it is. With none, what a playthrough is. It reads
 * nothing itself: {@link Runs} follows the runs, so a change to them
 * redraws that and not the page. */
export function Playthroughs() {
  const [creating, setCreating] = useState(false);
  return (
    <Page>
      <SetupNote />
      <Runs onNew={() => setCreating(true)} />
      <NewRunDialog open={creating} onClose={() => setCreating(false)} />
    </Page>
  );
}

/** Props for {@link Runs}. */
interface RunsProps {
  /** Opens the dialog that makes a playthrough. */
  onNew: () => void;
}

/** The runs, once they load: the run to continue, then each group. With
 * none, what a playthrough is. Subscribes to the runs and to dev tools,
 * which list more of them. */
function Runs({ onNew }: RunsProps) {
  const rows = useRuns((s) => s.rows);
  const loaded = useRuns((s) => s.loaded);
  const error = useRuns((s) => s.error);
  const devTools = useDevTools();
  const runs = useMemo(() => listed(rows, devTools), [rows, devTools]);
  const groups = useMemo(() => groupRuns(runs), [runs]);
  const last = useMemo(() => lastPlayedRun(runs), [runs]);
  const showTarget = new Set(runs.map((r) => r.run.target)).size > 1;
  return (
    <LoadGate loaded={loaded} error={error}>
      {runs.length === 0 ? (
        <PlaythroughsEmpty onNew={onNew} />
      ) : (
        <>
          <PageHeader
            title="Playthroughs"
            description="Each one is a seed with its own save"
            actions={
              <>
                <RestoreVanilla />
                <Button onClick={onNew}>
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
  );
}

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
