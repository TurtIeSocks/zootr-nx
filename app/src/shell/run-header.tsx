import { BackItem } from "@/shell/back-item";
import { RunNav } from "@/shell/run-nav";
import { useRoute } from "@/stores/route";
import { useRunRow } from "@/stores/runs";

/** The top of the sidebar inside a run: the way back to Playthroughs, then
 * the run itself, which is the nav item for Play. */
export function RunHeader() {
  return (
    <div className="mb-4 flex flex-col gap-2">
      <BackItem to={{ tab: "Play", run: null }}>Playthroughs</BackItem>
      <RunHere />
    </div>
  );
}

/** The run's nav item, once its row is known. */
function RunHere() {
  const run = useRoute((s) => s.run);

  const row = useRunRow(run);

  return row && <RunNav row={row} />;
}
