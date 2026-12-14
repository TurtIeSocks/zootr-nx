import { useEffect, useMemo } from "react";
import { commands, type SlotRow } from "@/bindings";
import { Card } from "@/components/card";
import { call } from "@/lib/api";
import { pickSlot } from "@/lib/save/tabs";
import { useLoad } from "@/lib/use-load";
import { Loading } from "@/routes/save/loading";
import { SlotList } from "@/routes/save/slot-list";
import { useRoute } from "@/stores/route";
import { useUi } from "@/stores/ui";

const loadSlots = ({ run }: { version: number; run: string | null }) =>
  call(commands.saveSlots(run));

/** Props for {@link SlotsLoader}. */
interface SlotsLoaderProps {
  /** Reads the slots again when it changes. */
  version: number;
}

/** Reads the slots of the open run's save, again when `version` moves,
 * and shows them in a card. Subscribes to the open run. */
export function SlotsLoader({ version }: SlotsLoaderProps) {
  const run = useRoute((s) => s.run);

  const key = useMemo(() => ({ version, run }), [version, run]);

  const slots = useLoad(loadSlots, key, true);

  return (
    <Loading loaded={slots}>
      {(rows) => (
        <>
          <FollowSlots rows={rows} />
          <Card>
            <div className="flex flex-col gap-2 p-3">
              <SlotList rows={rows} />
            </div>
          </Card>
        </>
      )}
    </Loading>
  );
}

/** Picks the newest slot when none is, or the picked one is gone, and
 * takes the picked slot's stamp once it's read again after a save. It
 * draws nothing, so the page doesn't redraw as the slot and stamp move. */
function FollowSlots({ rows }: { rows: SlotRow[] }) {
  const slot = useUi((s) => s.save.slot);
  const [stamp, setStamp] = useUi.usePath("save.stamp");

  useEffect(() => {
    const row = rows.find((r) => r.slot === slot);
    const first = rows[0];
    if (!row) {
      if (first) pickSlot(first.slot, first.stamp);
    } else if (stamp === null) {
      setStamp(row.stamp);
    }
  }, [rows, slot, stamp, setStamp]);

  return null;
}
