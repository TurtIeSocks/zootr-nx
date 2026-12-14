import { useState } from "react";
import { commands } from "@/bindings";
import { Input } from "@/components/ui/input";
import { usePanelStore } from "@/features/map-view/panel-store";
import { checksIn, roomsNow } from "@/features/map-view/rooms-data";
import { KEEP } from "@/features/map-view/selection-card/keep";
import { PartPicker } from "@/features/map-view/selection-card/part-picker";
import { WriteButton } from "@/features/map-view/selection-card/write-button";
import { call } from "@/lib/api";
import { useRun } from "@/lib/request";

/** What to write to every selected check: a need, a why, a part, each
 * left as it stands when empty. It writes them all or none, then reads
 * the logic again and clears the selection. */
export function SelectionForm() {
  const run = useRun();
  const store = usePanelStore();

  const [needs, setNeeds] = useState("");
  const [why, setWhy] = useState("");
  const [part, setPart] = useState(KEEP);

  const moved = part === KEEP ? null : part;
  const asks = !!(needs.trim() || why.trim() || moved);

  return (
    <form
      className="mt-2 flex flex-col gap-1.5 border-line border-t pt-2"
      onSubmit={(e) => {
        e.preventDefault();
        run(async () => {
          const panel = store.getState();
          const { rooms } = await roomsNow(panel);
          const checks = checksIn(rooms, panel.selected);
          await call(commands.devSetChecks(checks, needs, why, moved));
          store.getState().unselect();
          store.getState().dev.reload?.();
        });
      }}
    >
      <Input
        aria-label="Needs of every selected check"
        placeholder="needs: keep each one's"
        value={needs}
        onChange={(e) => setNeeds(e.target.value)}
        className="h-7 font-mono text-xs"
      />
      <Input
        aria-label="Why, for every selected check"
        placeholder="why: keep each one's"
        value={why}
        onChange={(e) => setWhy(e.target.value)}
        className="h-7 text-xs"
      />
      <PartPicker value={part} onChange={setPart} />
      <WriteButton asks={asks} />
    </form>
  );
}
