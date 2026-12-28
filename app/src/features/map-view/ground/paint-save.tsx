import { useEffect, useEffectEvent } from "react";
import { commands, type MapShown } from "@/bindings";
import { useGameRooms } from "@/features/map-view/game-rooms-data";
import {
  closePaint,
  metresOf,
  paintNow,
  setPaint,
} from "@/features/map-view/paint-tool";
import { usePanelStore } from "@/features/map-view/panel-store";
import { homeAt } from "@/features/map-view/room-under";
import { isPart, useRooms } from "@/features/map-view/rooms-data";
import { floorOn, useView3d } from "@/features/map-view/view-3d";
import { drawZone, outlineZone } from "@/features/map-view/zone-save";
import { call } from "@/lib/api";
import { type Corner, partsOf, ringsOf } from "@/lib/map/rings";
import { toast } from "@/lib/toast";
import { useShell } from "@/stores/shell";
import { othersOf, shapeOf } from "./use-picked-zone";

/** Props for {@link PaintSave}. */
interface PaintSaveProps {
  area: string;
  map: string;
  floor: string | null;
  /** The dungeon shown, by its picture, or empty off a dungeon. */
  dungeon: string;
  /** The state it's in. */
  shown: MapShown;
}

/** Saves the paint once that's asked for: as the outline of the zone it
 * changes, or as a new zone in the room it's in, ready to name. One that
 * fails leaves the paint out. */
export function PaintSave({
  area,
  map,
  floor,
  dungeon,
  shown,
}: PaintSaveProps) {
  const asked = useShell((s) => s.pages?.paint?.saving);

  const rooms = useRooms(map);
  const drawn = useGameRooms(dungeon);

  const panel = usePanelStore();
  const view = useView3d();

  /** Saves it. Returns why it couldn't, if it can say. */
  const save = useEffectEvent(async (): Promise<string | undefined> => {
    const paint = paintNow();
    if (!paint) return;
    if (rooms.status === "error") throw new Error(rooms.error);
    if (drawn.status === "error") throw new Error(drawn.error);
    if (rooms.status !== "ok" || drawn.status !== "ok")
      return "The map's zones are still being read";
    const zones = rooms.data.rooms;
    const { zone } = paint;
    const had = zone && zones.find((z) => isPart(z, zone));
    if (zone && !had) return `${zone.label} is gone`;
    const made = await call(
      commands.mapPaintOutline(area, shown, {
        squares: [...paint.painted.values()].map(([x = 0, y = 0, z = 0]) => [
          x,
          y,
          z,
        ]),
        had: shapeOf(had),
        others: paint.apart ? othersOf(zones) : [],
      }),
    );
    const rings = ringsOf(made.rings, made.heights);
    if (had && sameRings(had.outline, partsOf(rings).rings))
      return "Too little changed to move its outline";
    const [x, y, z] = made.at.map((v) => v ?? 0) as [number, number, number];
    const p: Corner = [x, z, y];
    const on = floorOn(view, p, floor);
    const how = { paint, note: offSaid(made.off) };
    if (had) {
      const home = { map, ...had, floor: had.floor ?? on };
      await outlineZone(panel, home, had.part, rings, how);
      return;
    }
    const home = homeAt(map, zones, dungeon ? drawn.data : null, on, p);
    if (typeof home === "string") return home;
    await drawZone(panel, home, rings, { ...how, at: [x, y, z] });
  });

  useEffect(() => {
    if (!asked) return;
    save()
      .then((why) => {
        if (why) toast.info(why);
        else if (paintNow()?.saving) closePaint();
      })
      .catch(toast.error)
      .finally(() => {
        if (paintNow()?.saving) setPaint({ saving: undefined });
      });
  }, [asked]);

  return null;
}

/** Whether two outlines have the same corners. */
const sameRings = (a: unknown, b: unknown) =>
  JSON.stringify(a) === JSON.stringify(b);

/** What a save says where the outline takes another floor than the paint's
 * for `off` squares. */
const offSaid = (off: number) =>
  off > 0
    ? `${metresOf(off)} of it takes the floor above or below: check it there`
    : undefined;
