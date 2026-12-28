import { useRef } from "react";
import { pickJoin, toolOut } from "@/features/map-view/join-picks";
import { usePanelStore } from "@/features/map-view/panel-store";
import {
  floorOf,
  isPart,
  openPart,
  type RoomAt,
  roomsOf,
} from "@/features/map-view/rooms-data";
import { snapAll } from "@/features/map-view/snapped";
import { useDrag } from "@/features/map-view/use-drag";
import { useSpot } from "@/features/map-view/use-spot";
import { zoneSlide } from "@/features/map-view/zone-edit";
import { useShell } from "@/stores/shell";

/** The pointer on zone `at`, for its floor and its name: a click opens its
 * card, a shift click picks it to join, and while every zone is edited a drag moves it, if it's `drawn` in
 * a hand-owned place. A shift drag stays the map's, which picks checks. */
export function useZoneGrip(at: RoomAt, drawn: boolean) {
  const edits = useShell((s) => s.pages?.editZones) ?? false;

  const panel = usePanelStore();
  const spot = useSpot();

  // The zone dragged, once the map's rooms, which are read by now, are here.
  const held = useRef<ReturnType<typeof zoneSlide> | null>(null);

  const { dragged, handlers } = useDrag({
    move: (e, [x, z, y], [fx, fz]) =>
      held.current?.move([x - fx, z - fz], (rings, borders) =>
        snapAll({ e, spot }, rings, borders, y),
      ),
    drop: () => held.current?.drop(),
    level: true,
  });

  const onClick = (e: React.MouseEvent) => {
    if (dragged.current) return;
    if (e.shiftKey && !toolOut()) pickJoin(at);
    else openPart(at);
  };

  if (!edits || !drawn) return { onClick };

  const grab = async () => {
    held.current = null;
    const s = panel.getState();
    const { rooms } = await roomsOf(s, at.map);
    const zone = rooms.find((r) => isPart(r, at));
    const where = { map: at.map, floor: floorOf(s) };
    if (zone) held.current = zoneSlide(panel, where, zone, rooms);
  };

  return {
    ...handlers,
    onClick,
    onPointerDown: (e: React.PointerEvent<SVGElement>) => {
      dragged.current = false;
      if (e.shiftKey) return;
      handlers.onPointerDown(e);
      void grab();
    },
    style: { cursor: "move" },
  };
}
