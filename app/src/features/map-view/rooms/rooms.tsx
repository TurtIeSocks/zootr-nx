import type { Area } from "@/bindings";
import { usePanel } from "@/features/map-view/panel-store";
import { Doors } from "@/features/map-view/rooms/doors";
import { Landmarks } from "@/features/map-view/rooms/landmarks";
import { RoomLinks } from "@/features/map-view/rooms/room-links";
import {
  type RoomsWhere,
  roomsWhere,
} from "@/features/map-view/rooms/room-spots";
import { SignPieces } from "@/features/map-view/rooms/sign-pieces";
import { Signs } from "@/features/map-view/rooms/signs";
import { SwitchLines } from "@/features/map-view/rooms/switch-lines";
import type { Box, Level } from "@/lib/map/levels";
import { useUi } from "@/stores/ui";

/** Props for {@link Rooms}. */
interface RoomsProps {
  /** The area shown, none on the world map. */
  area: Area | undefined;
  level: Level;
  frame: Box;
  r: number;
  onLevel: (level: Level) => void;
}

/** What dev mode draws of the logic over an area's or a dungeon floor's
 * picture (map rooms layer spec, landmark derive spec): its layers, and
 * the lines from the door or the switch, or the pieces of the puzzle, whose
 * card is open, whichever layers are on. */
export function Rooms({ area, level, frame, r, onLevel }: RoomsProps) {
  const dev = usePanel((s) => s.dev.on);

  const where = roomsWhere(area, level, frame);

  if (!dev || !where) return null;

  return (
    <>
      <SwitchLines
        map={where.map}
        floor={where.floor}
        r={r}
        level={level}
        onLevel={onLevel}
      />
      <SignPieces map={where.map} floor={where.floor} r={r} />
      <Layers {...where} r={r} />
    </>
  );
}

/** The layers whose boxes are on: the links between the logic's parts, of
 * yours, derive's or both; the Landmarks layer, what asks
 * a skill of Link; the Doors layer, each door by what holds it shut; and
 * the Not mapped layer's warning signs. */
function Layers(props: RoomsWhere & { r: number }) {
  const links = useUi((s) => s.mapLinks || s.mapDerived);
  const doors = useUi((s) => s.mapDoors);
  const landmarks = useUi((s) => s.mapLandmarks);
  const signs = useUi((s) => s.mapSigns);

  if (!(links || doors || landmarks || signs)) return null;

  return (
    <>
      {links && <RoomLinks {...props} />}
      {landmarks && <Landmarks {...props} />}
      {/* Over the landmarks: a door takes clicks, which they don't. */}
      {doors && <Doors {...props} />}
      {signs && <Signs {...props} />}
    </>
  );
}
