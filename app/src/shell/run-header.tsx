import { ArrowLeft } from "lucide-react";
import { RunNav } from "@/shell/run-nav";
import { useRoute } from "@/stores/route";
import { useRunRow } from "@/stores/runs";
import { go } from "@/stores/shell";

/** The top of the sidebar inside a run: the way back to Playthroughs, then
 * the run itself, which is the nav item for Play. */
export function RunHeader() {
  return (
    <div className="mb-4 flex flex-col gap-2">
      <button
        type="button"
        onClick={() => go({ tab: "Play", run: null })}
        className="flex h-8 w-full cursor-pointer items-center gap-2 rounded-md px-2 text-left font-medium text-[13.5px] text-ink transition-colors duration-(--duration-fast) ease-out hover:bg-sidebar-hover [&>svg]:size-4 [&>svg]:text-ink-muted"
      >
        <ArrowLeft aria-hidden />
        Playthroughs
      </button>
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
