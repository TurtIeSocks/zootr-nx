import type { RunRow } from "@/bindings";
import { LatestFinds } from "@/routes/play/latest-finds";
import { RunStats } from "@/routes/play/run-stats";
import { SettingsLocked } from "@/routes/play/settings-locked";
import { Shortcuts } from "@/routes/play/shortcuts";

/** Below a started standard run's hero: where the game stands, its
 * latest finds beside the tracker's pages, and its locked settings. */
export function RunStarted({ row }: { row: RunRow }) {
  const seed = row.run.seed ? Number(row.run.seed) : undefined;

  return (
    <>
      <RunStats row={row} />
      <div className="grid grid-cols-2 items-stretch gap-3">
        {seed !== undefined && <LatestFinds seed={seed} />}
        <Shortcuts row={row} />
      </div>
      <SettingsLocked row={row} />
    </>
  );
}
