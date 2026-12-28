import { useMemo } from "react";
import type { Area, DevRoom } from "@/bindings";
import { LinkEnds } from "@/features/map-view/link-ends";
import { usePanel, usePanelStore } from "@/features/map-view/panel-store";
import { RingHandles } from "@/features/map-view/ring-handles";
import { RingLine } from "@/features/map-view/ring-line";
import { type RoomsWhere, roomsWhere } from "@/features/map-view/rooms";
import {
  isPart,
  type RoomAt,
  roomKey,
  roomOf,
  useRooms,
  zoneSpot,
} from "@/features/map-view/rooms-data";
import { useView3d } from "@/features/map-view/view-3d";
import { useEdited, zoneActions } from "@/features/map-view/zone-edit";
import { ZoneLinks } from "@/features/map-view/zone-links";
import type { Box, Level } from "@/lib/map/levels";
import { ringsOf } from "@/lib/map/rings";
import { useChecks } from "@/stores/checks";
import { useShell } from "@/stores/shell";
import { useUi } from "@/stores/ui";

/** Props for {@link ZoneCorners}. */
interface ZoneCornersProps {
  /** The area shown, none on the world map. */
  area: Area | undefined;
  level: Level;
  frame: Box;
  r: number;
}

/** With debug on, the corners of the zone whose card is open, or of every
 * zone while they're all edited: to drag, add to and right-click away, each
 * change saved (map debug tools spec, 3), and the ends of its links' arrows.
 * An outline being drawn has its own, and paint and a split have none. Subscribes to
 * what's picked, whether they're all edited, whether one is drawn, painted or
 * split and to the Zones layer. */
export function ZoneCorners({ area, level, frame, r }: ZoneCornersProps) {
  const picked = useChecks((s) => s.picked);
  const edits = useShell((s) => s.pages?.editZones) ?? false;
  const zones = useUi((s) => s.mapZones);
  const drawing = useShell(
    ({ pages }) => !!(pages?.outline || pages?.paint || pages?.split),
  );

  const debug = usePanel((s) => s.dev.on && !s.bare);

  const where = roomsWhere(area, level, frame);
  const at = roomOf(picked ?? "");
  const all = edits && zones;

  if (!debug || drawing || !where) return null;

  if (!all && at?.map !== where.map) return null;

  return (
    <>
      {zones && <Corners where={where} at={at} all={all} r={r} />}
      <LinkEnds where={where} at={at} all={all} r={r} />
    </>
  );
}

/** Props for {@link Corners}. */
interface CornersProps {
  where: RoomsWhere;
  /** The zone whose card is open. */
  at: RoomAt | null;
  /** They're of every zone, not only that one. */
  all: boolean;
  r: number;
}

/** The corners of each zone on the floor shown whose place is hand-owned,
 * the open one's on top: zones that snapped share corners. Under them, the
 * marks that link two that meet.
 * Subscribes to the map's rooms. */
function Corners({ where, at, all, r }: CornersProps) {
  const rooms = useRooms(where.map);

  if (rooms.status !== "ok") return null;

  const shown = rooms.data.rooms.filter((z) => z.drawn && zoneSpot(z, where));
  const open = shown.filter((z) => at?.map === where.map && isPart(z, at));
  const rest = all ? shown.filter((z) => !open.includes(z)) : [];

  return (
    <>
      {shown.map((zone) => (
        <EditedLine
          key={roomKey({ map: where.map, ...zone })}
          map={where.map}
          zone={zone}
          r={r}
        />
      ))}
      <ZoneLinks
        map={where.map}
        zones={[...open, ...rest]}
        all={shown}
        links={rooms.data.links}
        r={r}
      />
      {[...rest, ...open].map((zone) => (
        <Handles
          key={roomKey({ map: where.map, ...zone })}
          map={where.map}
          floor={where.floor}
          zone={zone}
          rooms={rooms.data.rooms}
          r={r}
        />
      ))}
    </>
  );
}

/** On the 3D map, `zone`'s border while a change to it is saved: its tint
 * follows only once it's let go. Subscribes to the change. */
function EditedLine({
  map,
  zone,
  r,
}: Pick<HandlesProps, "map" | "zone" | "r">) {
  const edited = useEdited(roomKey({ map, ...zone }));

  const view = useView3d();

  if (!view) return null;

  return edited?.map((ring, k) => (
    // biome-ignore lint/suspicious/noArrayIndexKey: a ring is its place in its outline
    <RingLine key={k} ring={ring} y={zone.height} r={r} />
  ));
}

/** Props for {@link Handles}. */
interface HandlesProps {
  map: string;
  floor: string | null;
  zone: DevRoom;
  /** The map's zones, which this one's corners snap to. */
  rooms: DevRoom[];
  r: number;
}

/** The outline's handles, as a change being saved has it. Subscribes to
 * that. */
function Handles({ map, floor, zone, rooms, r }: HandlesProps) {
  const edited = useEdited(roomKey({ map, ...zone }));

  const panel = usePanelStore();

  const actions = useMemo(
    () => zoneActions(panel, { map, floor }, zone, rooms),
    [panel, map, floor, zone, rooms],
  );

  return (
    <g data-zone-corners={zone.part}>
      <RingHandles
        rings={edited ?? ringsOf(zone.outline, zone.heights)}
        y={zone.height}
        r={r}
        actions={actions}
      />
    </g>
  );
}
