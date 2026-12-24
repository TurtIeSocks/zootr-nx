import type { Area } from "@/bindings";
import { usePanel } from "@/features/map-view/panel-store";
import { KeyDoors } from "@/features/map-view/rooms/key-doors";
import { Landmarks } from "@/features/map-view/rooms/landmarks";
import { RoomLinks } from "@/features/map-view/rooms/room-links";
import { roomsWhere } from "@/features/map-view/rooms/room-spots";
import type { Box, Level } from "@/lib/map/levels";
import { useUi } from "@/stores/ui";

/** Props for {@link Rooms}. */
interface RoomsProps {
  /** The area shown, none on the world map. */
  area: Area | undefined;
  level: Level;
  frame: Box;
  r: number;
}

/** Dev mode's logic layers (map rooms layer spec, landmark derive spec)
 * over an area's or a dungeon floor's picture, each while dev mode and its
 * box are on: the links between the logic's parts, with the Derived pieces
 * they run between; the Key doors layer, each small-key door with its keys;
 * and the Landmarks layer, what asks a skill of Link. */
export function Rooms({ area, level, frame, r }: RoomsProps) {
  const rooms = useUi((s) => s.mapDerived);
  const doors = useUi((s) => s.mapKeyDoors);
  const landmarks = useUi((s) => s.mapLandmarks);

  const dev = usePanel((s) => s.dev.on);

  const where = roomsWhere(area, level, frame);

  if (!dev || !(rooms || doors || landmarks) || !where) return null;

  const { map, floor, frame: within } = where;

  return (
    <>
      {rooms && <RoomLinks map={map} floor={floor} frame={within} r={r} />}
      {doors && <KeyDoors map={map} floor={floor} frame={within} r={r} />}
      {landmarks && <Landmarks map={map} floor={floor} frame={within} r={r} />}
    </>
  );
}
