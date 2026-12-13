import { useEffect } from "react";
import type { RunRow } from "@/bindings";
import { Page } from "@/components/page-header";
import { RunSettings } from "@/features/generate";
import { RoomCard, SlotCard } from "@/routes/play/archipelago-panel";
import { RunHero } from "@/routes/play/run-hero";
import { RunStarted } from "@/routes/play/run-started";
import { init } from "@/stores/ap";
import { useRoute } from "@/stores/route";
import { useRunRow } from "@/stores/runs";

/** Below the run's card: by its kind and whether it has started. */
function Below({ row }: { row: RunRow }) {
  const started = row.state === "started";
  if (row.run.kind.type === "ap") {
    return started ? <RoomCard row={row} /> : <SlotCard row={row} />;
  }
  return started ? <RunStarted row={row} /> : <RunSettings row={row} />;
}

/** The open run's Play page: its card, then what its state and kind leave
 * to do. Play outside a run is the Playthroughs page. */
export function PlayView() {
  const run = useRoute((s) => s.run);
  const row = useRunRow(run);
  // Only an Archipelago run connects to a room, so only it listens to the
  // client.
  const ap = row?.run.kind.type === "ap";
  useEffect(() => {
    if (ap) void init();
  }, [ap]);
  return (
    <Page>
      {row && (
        <>
          <RunHero row={row} />
          <Below row={row} />
        </>
      )}
    </Page>
  );
}
