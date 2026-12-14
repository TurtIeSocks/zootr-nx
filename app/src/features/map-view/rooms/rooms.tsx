import type { Area } from "@/bindings";
import { usePanel } from "@/features/map-view/panel-store";
import { KeyDoors } from "@/features/map-view/rooms/key-doors";
import { Landmarks } from "@/features/map-view/rooms/landmarks";
import { RoomsOn } from "@/features/map-view/rooms/rooms-on";
import { type Box, isDungeon, type Level } from "@/lib/map/levels";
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
 * box are on: the Rooms layer, the logic's rooms and parts outlined with
 * their links; the Key doors layer, each small-key door with its keys;
 * and the Landmarks layer, what asks a skill of Link. */
export function Rooms({ area, level, frame, r }: RoomsProps) {
  const rooms = useUi((s) => s.mapRooms);
  const doors = useUi((s) => s.mapKeyDoors);
  const landmarks = useUi((s) => s.mapLandmarks);

  const dev = usePanel((s) => s.dev.on);

  const map = area?.maps[level.age];

  if (!dev || !(rooms || doors || landmarks) || !area || !map) return null;

  const dungeon = isDungeon(area);
  const floor = dungeon ? level.floor : null;
  const within = dungeon ? null : frame;

  return (
    <>
      {rooms && <RoomsOn map={map} floor={floor} frame={within} r={r} />}
      {doors && <KeyDoors map={map} floor={floor} frame={within} r={r} />}
      {landmarks && <Landmarks map={map} floor={floor} frame={within} r={r} />}
    </>
  );
}
