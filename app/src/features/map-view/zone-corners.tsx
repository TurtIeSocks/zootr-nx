import type { Area } from "@/bindings";
import { CornerDot } from "@/features/map-view/corner-dot";
import { usePanel, usePanelStore } from "@/features/map-view/panel-store";
import { type RoomsWhere, roomsWhere } from "@/features/map-view/rooms";
import {
  isPart,
  type RoomAt,
  roomOf,
  useRooms,
  zoneSpot,
} from "@/features/map-view/rooms-data";
import { cutZoneCorner } from "@/features/map-view/zone-cut";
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

/** With debug on, the corners of the zone whose card is open, to
 * right-click away (map debug tools spec, 3). An outline being drawn has
 * its own. Subscribes to what's picked and whether one is drawn. */
export function ZoneCorners({ area, level, frame, r }: ZoneCornersProps) {
  const picked = useChecks((s) => s.picked);
  const drawing = useShell(
    (s) => s.pages?.outline !== undefined && !s.pages.outline.sorted,
  );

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
  const panel = usePanelStore();

  const zone =
    rooms.status === "ok"
      ? rooms.data.rooms.find((z) => isPart(z, at))
      : undefined;

  if (!zone?.drawn || !zoneSpot(zone, where)) return null;

  return (
    <g data-zone-corners>
      {ringsOf(zone.outline).flatMap((ring, k) =>
        ring.map(([x, z], i) => (
          <CornerDot
            // biome-ignore lint/suspicious/noArrayIndexKey: a corner is its place in its ring
            key={`${k}:${i}`}
            data-zone-corner={`${k}:${i}`}
            x={x}
            z={z}
            r={r}
            className="pointer-events-auto cursor-context-menu"
            onCut={() => void cutZoneCorner(panel, where.map, zone, [k, i])}
          />
        )),
      )}
    </g>
  );
}
