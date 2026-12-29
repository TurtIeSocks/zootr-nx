import type { DevRoom } from "@/bindings";
import { usePanel } from "@/features/map-view/panel-store";
import {
  openPart,
  partLabel,
  roomKey,
  useRooms,
} from "@/features/map-view/rooms-data";
import { useCutOff } from "@/features/map-view/use-cut-off";
import { exitsTo } from "@/features/map-view/zone-exits";
import { useShell } from "@/stores/shell";

/** The exits no link gets Link to, the drafts found counted, each opening
 * its zone. */
export function CutOffExits({ map }: { map: string }) {
  const found = useShell((s) => s.pages?.linkDrafts?.found !== undefined);

  const zones = useCutOff(map);

  if (!found || zones.length === 0) return null;

  return (
    <section aria-label="Exits with no way in" className="text-xs">
      <h3 className="text-danger-ink">No link leads to</h3>
      <ul>
        {zones.map((z) => (
          <li key={roomKey({ map, room: z.room, part: z.part })}>
            <OpenZone map={map} zone={z} />
          </li>
        ))}
      </ul>
    </section>
  );
}

/** Props for {@link OpenZone}. */
interface OpenZoneProps {
  map: string;
  zone: DevRoom;
}

/** A zone cut off, with where its exits lead. A click opens its card. */
function OpenZone({ map, zone }: OpenZoneProps) {
  const state = usePanel((s) => s.state);

  const rooms = useRooms(map);

  const { room, part } = zone;
  const all = rooms.status === "ok" ? rooms.data.rooms : [zone];

  return (
    <button
      type="button"
      className="text-left hover:underline"
      onClick={() => openPart({ map, room, part })}
    >
      {partLabel(all, room, part)}: the exit to{" "}
      {exitsTo(state, map, zone).join(" and ")}
    </button>
  );
}
