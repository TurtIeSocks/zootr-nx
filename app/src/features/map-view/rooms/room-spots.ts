import { useMemo } from "react";
import type { Area, KeyDoor, Landmark, RoomShape } from "@/bindings";
import type { Spot } from "@/features/map-view/fan";
import { landmarkId, markKey } from "@/features/map-view/marks";
import { usePanel } from "@/features/map-view/panel-store";
import { useOutlines } from "@/features/map-view/rooms-data";
import { type Box, inside, isDungeon, type Level, xz } from "@/lib/map/levels";
import { useUi } from "@/stores/ui";

/** Where the rooms layers draw: the game map, a dungeon's floor, and an
 * area's frame (none in a dungeon, whose floor bounds it). */
export interface RoomsWhere {
  map: string;
  floor: string | null;
  frame: Box | null;
}

/** Where the rooms layers draw on `level`, none on the world map or an
 * age with no map. */
export function roomsWhere(
  area: Area | undefined,
  level: Level,
  frame: Box,
): RoomsWhere | null {
  const map = area?.maps[level.age];
  if (!area || !map) return null;
  const dungeon = isDungeon(area);
  return {
    map,
    floor: dungeon ? level.floor : null,
    frame: dungeon ? null : frame,
  };
}

/** Whether `p` stands on the floor and in the frame drawn. */
const on = (
  p: { floor: string | null; at: (number | null)[] },
  floor: string | null,
  frame: Box | null,
) => p.floor === floor && (!frame || inside(frame, ...xz(p)));

/** The parts drawn, by where their labels stand. */
export const shapesOn = (
  shapes: RoomShape[],
  floor: string | null,
  frame: Box | null,
) => shapes.filter((s) => on({ floor: s.floor, at: s.label }, floor, frame));

/** The small-key doors the Key doors layer draws. */
export const doorsOn = (
  doors: KeyDoor[],
  floor: string | null,
  frame: Box | null,
) => doors.filter((d) => on(d, floor, frame));

/** The landmarks the Landmarks layer draws: doors are the Key doors
 * layer's. */
export const landmarksOn = (
  landmarks: Landmark[],
  floor: string | null,
  frame: Box | null,
) => landmarks.filter((l) => l.sort !== "door" && on(l, floor, frame));

/** The spots of the key doors and landmarks drawn on `level`, at their
 * size setting's radius, for the spread: none unless dev mode and their
 * layer are on. */
export function useRoomSpots(
  area: Area | undefined,
  level: Level,
  frame: Box,
  r: number,
): Spot[] {
  const doors = useUi((s) => s.mapKeyDoors);
  const landmarks = useUi((s) => s.mapLandmarks);
  const size = useUi((s) => s.mapRoomSize);

  const dev = usePanel((s) => s.dev.on);

  const where =
    dev && (doors || landmarks) ? roomsWhere(area, level, frame) : null;
  const map = where?.map ?? null;

  const outlines = useOutlines(map);

  const floor = where?.floor ?? null;
  const within = where?.frame ?? null;
  const data = outlines.status === "ok" ? outlines.data : null;

  // Kept: the spread compares it, and the map redraws on a poll.
  return useMemo(() => {
    if (!map || !data) return [];
    const spot = (
      kind: "door" | "landmark",
      id: string,
      p: { at: (number | null)[] },
    ) => {
      const [x, z] = xz(p);
      return { hash: markKey({ kind, map, id }), x, z, r: r * size };
    };
    return [
      ...(doors
        ? doorsOn(data.doors, floor, within).map((d) => spot("door", d.id, d))
        : []),
      ...(landmarks
        ? landmarksOn(data.landmarks, floor, within).map((l) =>
            spot("landmark", landmarkId(l), l),
          )
        : []),
    ];
  }, [map, data, floor, within, doors, landmarks, r, size]);
}
