import type { DevRoom } from "@/bindings";
import { GhostButton } from "@/components/buttons/ghost";
import { usePanelStore } from "@/features/map-view/panel-store";
import { dropPicks, joinPicks } from "@/features/map-view/zone-picks";
import { useBusy, useRun } from "@/lib/request";
import { useShell } from "@/stores/shell";

/** Props for {@link PicksBar}. */
interface PicksBarProps {
  map: string;
  /** The room or zone the card shows. */
  room: DevRoom;
}

/** The game's floor zones picked in this card's room (draw the logic spec,
 * 3), to make a zone of or drop. Subscribes to where they are. */
export function PicksBar({ map, room }: PicksBarProps) {
  const on = useShell((s) => s.pages?.picks?.map);
  const of = useShell((s) => s.pages?.picks?.room) ?? room.room;

  if (on !== map || of !== room.room) return null;

  return (
    <section
      aria-label="Floor picked"
      className="mt-2 rounded border border-line p-2 text-xs"
    >
      <Count />
      <p className="text-ink-faint">
        Click another on the map to add it, or one of them to drop it.
      </p>
      <div className="mt-1 flex gap-1.5">
        <MakeZone room={room} />
        <GhostButton onClick={dropPicks}>Drop them</GhostButton>
      </div>
    </section>
  );
}

/** How many are picked. */
function Count() {
  const n = useShell((s) => s.pages?.picks?.ids.length) ?? 0;

  return (
    <p>{n === 1 ? "1 piece of floor picked" : `${n} pieces of floor picked`}</p>
  );
}

/** Joins them into a new zone, in the card's request. */
function MakeZone({ room }: Pick<PicksBarProps, "room">) {
  const busy = useBusy();
  const run = useRun();
  const panel = usePanelStore();

  return (
    <GhostButton
      disabled={busy}
      onClick={() => run(() => joinPicks(panel, room))}
    >
      Make a zone
    </GhostButton>
  );
}
