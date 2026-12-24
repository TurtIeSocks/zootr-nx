import type { DevRoom } from "@/bindings";
import { GhostButton } from "@/components/buttons/ghost";
import { clearOutline, saveOutline } from "@/features/map-view/outline-draft";
import { SaveField } from "@/features/map-view/room-card/save-field";
import { useRoomLabel } from "@/features/map-view/room-card/use-room-label";
import { WriteButton } from "@/features/map-view/room-card/write-button";
import { useShell } from "@/stores/shell";

/** Props for {@link OutlineBar}. */
interface OutlineBarProps {
  map: string;
  /** The room or zone the card shows. */
  room: DevRoom;
}

/** The outline being drawn for this card's zone, or a new zone of this
 * room (hand-owned places spec, C4): how to draw it while it's open,
 * its save once closed, and what the save moved. Subscribes to whose
 * outline it is. */
export function OutlineBar({ map, room }: OutlineBarProps) {
  const leaf = useShell((s) => s.pages?.outline?.leaf);
  const zone = useShell((s) => s.pages?.outline?.zone);

  const here = zone === room.part || (zone === null && room.part === "a");

  if (leaf !== room.leaf || !here) return null;

  return (
    <section
      aria-label="Outline"
      className="mt-2 rounded border border-line p-2 text-xs"
    >
      <Step map={map} room={room} />
      <Close />
    </section>
  );
}

/** Where the draft stands: drawn, closed or saved. Subscribes to the
 * last two. */
function Step({ map, room }: OutlineBarProps) {
  const closed = useShell((s) => s.pages?.outline?.closed);
  const saved = useShell((s) => s.pages?.outline?.sorted);

  if (saved) return <Moved />;

  if (closed) return <Save map={map} room={room} />;

  return (
    <p className="text-ink-faint">
      Click the map for each corner, then the first to close it. Backspace drops
      the last, Escape stops.
    </p>
  );
}

/** How many the save moved each way, and what it had no position for.
 * Subscribes to the save's result. */
function Moved() {
  const sorted = useShell((s) => s.pages?.outline?.sorted);

  if (!sorted) return null;

  return (
    <div>
      <p>
        {sorted.joined} joined the zone, {sorted.left} went back to the room.
      </p>
      {sorted.unplaced.length > 0 && (
        <p className="mt-1 text-ink-faint">
          No position, left where they were: {sorted.unplaced.join(", ")}
        </p>
      )}
    </div>
  );
}

/** The save of a closed ring: a new zone's asks its name first.
 * Subscribes to whether it's a new zone. */
function Save({ map, room }: OutlineBarProps) {
  const zone = useShell((s) => s.pages?.outline?.zone);

  if (zone === null) return <NewZone map={map} room={room} />;

  return (
    <WriteButton write={() => saveOutline()}>Save the outline</WriteButton>
  );
}

/** A new zone's name, which saves it with its outline. Its spot is the one
 * its floor zones gave, or where the room's label stands. Subscribes to the
 * first. */
function NewZone({ map, room }: OutlineBarProps) {
  const spot = useShell((s) => s.pages?.outline?.at);

  const label = useRoomLabel(map, room);

  const at = spot ?? label;

  return (
    <SaveField
      value=""
      label="Name of the new zone"
      placeholder="Name the new zone"
      off={!at}
      save={(name) => saveOutline(name, at)}
    />
  );
}

/** Drops the draft: Done once saved, else Cancel. Subscribes to whether
 * it's saved. */
function Close() {
  const saved = useShell((s) => s.pages?.outline?.sorted);

  if (saved)
    return (
      <GhostButton className="mt-1" onClick={clearOutline}>
        Done
      </GhostButton>
    );

  return (
    <GhostButton className="mt-1" onClick={clearOutline}>
      Cancel
    </GhostButton>
  );
}
