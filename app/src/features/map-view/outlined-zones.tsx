import { memo } from "react";
import type { Area, DevRoom } from "@/bindings";
import { useDebugLayer } from "@/features/map-view/debug-layers";
import { ExitNames } from "@/features/map-view/exit-names";
import { MapText } from "@/features/map-view/map-text";
import { OnFloor } from "@/features/map-view/on-floor";
import { type RoomsWhere, roomsWhere } from "@/features/map-view/rooms";
import {
  openPart,
  partName,
  roomKey,
  tint,
  useRooms,
  zoneSpot,
} from "@/features/map-view/rooms-data";
import { useZoneGrip } from "@/features/map-view/use-zone-grip";
import { near } from "@/features/map-view/view-3d";
import { ZoneArea } from "@/features/map-view/zone-area";
import { useEdited } from "@/features/map-view/zone-edit";
import type { Box, Level } from "@/lib/map/levels";
import { ringsOf, slideOf } from "@/lib/map/rings";

/** Props for {@link OutlinedZones}. */
interface OutlinedZonesProps {
  /** The area shown, none on the world map. */
  area: Area | undefined;
  level: Level;
  frame: Box;
  r: number;
}

/** The Zones layer: each zone outlined by hand (draw the logic spec, 4),
 * over the game's floors. A click opens its card. */
export function OutlinedZones({ area, level, frame, r }: OutlinedZonesProps) {
  const on = useDebugLayer("mapZones");

  const where = roomsWhere(area, level, frame);

  if (!on || !where) return null;

  return (
    <Zones map={where.map} floor={where.floor} frame={where.frame} r={r} />
  );
}

/** The zones on the floor shown, then each one's name. Memoized: the map
 * redraws on every pan, which changes none of this. Subscribes to the
 * map's rooms, which read quicker than its outlines, so a zone draws as
 * soon as it's saved. */
const Zones = memo(function Zones({
  map,
  floor,
  frame,
  r,
}: RoomsWhere & { r: number }) {
  const rooms = useRooms(map);

  const zones =
    rooms.status === "ok"
      ? rooms.data.rooms.flatMap((zone) => {
          const spot = zoneSpot(zone, { map, floor, frame });
          return spot ? [{ zone, ...spot }] : [];
        })
      : [];

  return (
    <g data-outlined-zones className="pointer-events-none">
      {zones.map(({ zone }) => (
        <ZoneArea
          key={keyOf(zone)}
          map={map}
          room={zone.room}
          part={zone.part}
          rings={zone.outline}
          heights={zone.heights}
          measured={zone.measured}
          y={zone.height}
          drawn={zone.drawn}
          r={r}
        />
      ))}
      {zones.map(({ zone, x, z }) => (
        <ZoneName key={keyOf(zone)} map={map} zone={zone} x={x} z={z} r={r} />
      ))}
    </g>
  );
});

/** A zone's key among its map's. */
const keyOf = (zone: DevRoom) => partName(zone.room, zone.part);

/** Props for {@link ZoneName}. */
interface ZoneNameProps {
  map: string;
  zone: DevRoom;
  x: number;
  z: number;
  r: number;
}

/** A zone's name inside its outline, which opens its card from the keys
 * too, with its checks counted. It drags as the floor under it does, and
 * goes with it. Subscribes to its outline while a change to it is saved. */
function ZoneName({ map, zone, x, z, r }: ZoneNameProps) {
  const at = { map, room: zone.room, part: zone.part };

  const edited = useEdited(roomKey(at));

  const grip = useZoneGrip(at, zone.drawn);

  const by = edited && slideOf(ringsOf(zone.outline), edited);
  const [dx, dz] = by ?? [0, 0];
  const spot = [x + dx, z + dz] as const;
  const name = zone.part_name ?? keyOf(zone);
  const count = zone.checks.length;

  return (
    // biome-ignore lint/a11y/useSemanticElements: an SVG mark has no button element
    <g
      role="button"
      tabIndex={0}
      aria-label={`Zone ${name}`}
      className="pointer-events-auto cursor-pointer"
      {...grip}
      onKeyDown={(e) => e.key === "Enter" && openPart(at)}
    >
      <OnFloor at={spot} on={near(zone.height)}>
        <MapText r={r} fill={tint(zone.room, zone.part)}>
          {count > 0 ? `${name} · ${count}` : name}
        </MapText>
        {zone.exits.length > 0 && <ExitNames map={map} zone={zone} r={r} />}
      </OnFloor>
    </g>
  );
}
