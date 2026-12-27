import { memo } from "react";
import type { Area, DevRoom } from "@/bindings";
import { MapText } from "@/features/map-view/map-text";
import { usePanel } from "@/features/map-view/panel-store";
import { type RoomsWhere, roomsWhere } from "@/features/map-view/rooms";
import {
  openPart,
  partName,
  ringsPath,
  roomKey,
  tint,
  useRooms,
  zoneSpot,
} from "@/features/map-view/rooms-data";
import { useZoneGrip } from "@/features/map-view/use-zone-grip";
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

/** In dev mode, each zone outlined by hand (draw the logic spec, 4), over
 * the game's floors whichever layers are on: a click opens its card. Not
 * on the minimap. */
export function OutlinedZones({ area, level, frame, r }: OutlinedZonesProps) {
  const dev = usePanel((s) => s.dev.on && !s.bare);

  const where = roomsWhere(area, level, frame);

  if (!dev || !where) return null;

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
          d={ringsPath(zone.outline)}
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
      <MapText x={x + dx} z={z + dz} r={r} fill={tint(zone.room, zone.part)}>
        {count > 0 ? `${name} · ${count}` : name}
      </MapText>
    </g>
  );
}
