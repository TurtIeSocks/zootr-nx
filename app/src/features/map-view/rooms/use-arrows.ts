import { useMemo } from "react";
import {
  arrowsOf,
  isYours,
  type LinkArrow,
} from "@/features/map-view/link-arrows";
import {
  type RoomsWhere,
  shapesOn,
} from "@/features/map-view/rooms/room-spots";
import {
  isPart,
  partLabel,
  type RoomAt,
  roomKey,
  useOutlines,
  useRooms,
} from "@/features/map-view/rooms-data";
import { useFloors } from "@/features/map-view/shown-levels";
import { useEdited } from "@/features/map-view/zone-edit";
import { type Ends, type Run, runOf, type Stand } from "@/lib/map/arrows";
import { xz } from "@/lib/map/levels";
import { type Corner, ringsOf, slideOf } from "@/lib/map/rings";
import { heightAt, nearestIn } from "@/lib/map/snap";
import { useShell } from "@/stores/shell";
import { useUi } from "@/stores/ui";

/** One end's room or zone. */
export interface ArrowSide extends Stand, RoomAt {
  /** How high it is, which says which floor it means. */
  y: number;
  /** Its place is hand-owned. */
  drawn: boolean;
  name: string;
}

/** An arrow whose two sides are on the map shown. */
export interface ShownArrow extends LinkArrow {
  from: ArrowSide;
  to: ArrowSide;
}

/** The arrows of the links the layers show: of yours, of derive's or both.
 * One to another floor shown too is on the floor it leaves.
 * Subscribes to the map's rooms and outlines. */
export function useArrows({ map, floor, frame }: RoomsWhere): ShownArrow[] {
  const yours = useUi((s) => s.mapLinks);
  const derived = useUi((s) => s.mapDerived);

  const rooms = useRooms(map);
  const outlines = useOutlines(map);
  const floors = useFloors(floor);

  const data = rooms.status === "ok" ? rooms.data : null;
  const shapes = outlines.status === "ok" ? outlines.data.shapes : null;

  // Kept: an arrow draws again only when its links or its sides change.
  return useMemo(() => {
    if (!data || !shapes) return [];
    const all = floors.flatMap((f) => shapesOn(shapes, f, frame));
    const side = (
      on: typeof all,
      room: number,
      part: string,
    ): ArrowSide | null => {
      const at = on.find((s) => s.room === room && s.part === part)?.label;
      if (!at) return null;
      const zone = data.rooms.find((r) => isPart(r, { room, part }));
      return {
        map,
        room,
        part,
        at: [...xz({ at })],
        y: at[1] ?? 0,
        rings: ringsOf(zone?.outline ?? [], zone?.heights),
        drawn: zone?.drawn ?? false,
        name: partLabel(data.rooms, room, part),
      };
    };
    const here = shapesOn(shapes, floor, frame);
    const links = data.links.filter((l) => (isYours(l) ? yours : derived));
    return arrowsOf(links).flatMap((arrow) => {
      const [l] = arrow.ways;
      const from = l && side(here, l.from_room, l.from);
      const to = l && side(all, l.to, l.to_part);
      const apart = l?.from_room !== l?.to || l?.from !== l?.to_part;
      return from && to && apart ? [{ ...arrow, from, to }] : [];
    });
  }, [map, floor, floors, frame, data, shapes, yours, derived]);
}

/** Where a side stands while a change to its outline is saved: it, and
 * where that puts an end placed in it. Subscribes to the outline. */
function useSide(side: ArrowSide) {
  const edited = useEdited(roomKey(side));

  if (!edited) return { stand: side, end: (p: Corner) => p };

  const [dx, dz] = slideOf(side.rings, edited) ?? [0, 0];
  const at: Corner = [side.at[0] + dx, side.at[1] + dz];

  return {
    stand: { at, rings: edited },
    end: ([x, z]: Corner) => nearestIn(edited, [x + dx, z + dz]),
  };
}

/** An arrow as it's drawn, and about how high its two ends are. */
interface HighRun extends Run {
  heights: [number, number];
}

/** Arrow `arrow` as it draws now: where its ends were placed, or are being
 * dragged, or else where the map picks. Subscribes to that and to its
 * sides' outlines. */
export function useRun(arrow: ShownArrow, r: number): HighRun {
  const { from, to, lane, ways, key } = arrow;

  const dragged = useShell((s) => s.pages?.linkEnds?.[`${from.map} ${key}`]);

  const a = useSide(from);
  const b = useSide(to);

  const saved = ways.find((l) => l.ends)?.ends;

  // A zone may be a hill: an end is as high as the border by it, not as the
  // zone's label.
  const placed = (ends: Ends): HighRun => ({
    ends,
    bow: 0,
    heights: [
      heightAt(a.stand.rings, ends[0]) ?? from.y,
      heightAt(b.stand.rings, ends[1]) ?? to.y,
    ],
  });

  if (dragged) return placed(dragged);

  if (!saved)
    return { ...runOf(a.stand, b.stand, lane, r), heights: [from.y, to.y] };

  const [[sx, sz], [ex, ez]] = saved;

  return placed([a.end([sx ?? 0, sz ?? 0]), b.end([ex ?? 0, ez ?? 0])]);
}
