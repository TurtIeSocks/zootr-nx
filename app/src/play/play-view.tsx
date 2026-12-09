import { useEffect } from "react";
import type { RunRow } from "@/bindings";
import { RoomCard, SlotCard } from "@/play/archipelago-panel";
import { RerollCard } from "@/play/reroll-card";
import { RunHero } from "@/play/run-hero";
import { RunSettings } from "@/play/run-settings";
import { StartedTabs } from "@/play/run-tabs";
import { Page } from "@/shell/page-header";
import { init } from "@/stores/ap";
import { useRoute } from "@/stores/route";
import { useRunRow } from "@/stores/runs";

/** Below the run's card: by its kind and whether it has started. */
function Below({ row }: { row: RunRow }) {
  const started = row.state === "started";
  if (row.run.kind.type === "ap") {
    return started ? <RoomCard row={row} /> : <SlotCard row={row} />;
  }
  return started ? (
    <>
      <StartedTabs row={row} />
      <RerollCard row={row} />
    </>
  ) : (
    <RunSettings row={row} />
  );
}

/** The open run's Play page: its card, then what its state and kind leave
 * to do. Play outside a run is the Playthroughs page. */
export function PlayView() {
  const [run] = useRoute.usePath("run");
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
