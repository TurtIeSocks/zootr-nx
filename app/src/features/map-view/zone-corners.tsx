import { useMemo } from "react";
import type { Area, DevRoom } from "@/bindings";
import { usePanel, usePanelStore } from "@/features/map-view/panel-store";
import { RingHandles } from "@/features/map-view/ring-handles";
import { type RoomsWhere, roomsWhere } from "@/features/map-view/rooms";
import {
  isPart,
  type RoomAt,
  roomKey,
  roomOf,
  useRooms,
  zoneSpot,
} from "@/features/map-view/rooms-data";
import { useEdited, zoneActions } from "@/features/map-view/zone-edit";
import type { Box, Level } from "@/lib/map/levels";
import { ringsOf } from "@/lib/map/rings";
import { useChecks } from "@/stores/checks";
import { useShell } from "@/stores/shell";

/** Props for {@link ZoneCorners}. */
interface ZoneCornersProps {
  /** The area shown, none on the world map. */
  area: Area | undefined;
  level: Level;
  frame: Box;
  r: number;
}

/** With debug on, the corners of the zone whose card is open, to drag, add
 * to and right-click away, each change saved (map debug tools spec, 3). An
 * outline being drawn has its own. Subscribes to what's picked and whether
 * one is drawn. */
export function ZoneCorners({ area, level, frame, r }: ZoneCornersProps) {
  const picked = useChecks((s) => s.picked);
  const drawing = useShell((s) => s.pages?.outline !== undefined);

  const debug = usePanel((s) => s.dev.on && !s.bare);

  const where = roomsWhere(area, level, frame);
  const at = roomOf(picked ?? "");

  if (!debug || drawing || !where || at?.map !== where.map) return null;

  return <Corners where={where} at={at} r={r} />;
}

/** Props for {@link Corners}. */
interface CornersProps {
  where: RoomsWhere;
  at: RoomAt;
  r: number;
}

/** The corners, where the zone is on the floor shown and its place is
 * hand-owned. Subscribes to the map's rooms. */
function Corners({ where, at, r }: CornersProps) {
  const rooms = useRooms(where.map);

  const zone =
    rooms.status === "ok"
      ? rooms.data.rooms.find((z) => isPart(z, at))
      : undefined;

  if (!zone?.drawn || !zoneSpot(zone, where)) return null;

  return <Handles map={where.map} zone={zone} r={r} />;
}

/** The outline's handles, as a change being saved has it. Subscribes to
 * that. */
function Handles({ map, zone, r }: { map: string; zone: DevRoom; r: number }) {
  const edited = useEdited(roomKey({ map, ...zone }));

  const panel = usePanelStore();

  const actions = useMemo(
    () => zoneActions(panel, map, zone),
    [panel, map, zone],
  );

  return (
    <g data-zone-corners>
      <RingHandles
        rings={edited ?? ringsOf(zone.outline)}
        r={r}
        actions={actions}
      />
    </g>
  );
}
