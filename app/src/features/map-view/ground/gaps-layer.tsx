import { useEffect, useEffectEvent } from "react";
import { commands, type DevRoom, type MapShown } from "@/bindings";
import { atWork } from "@/features/map-view/at-work";
import { inTurn, offerUndo, settled } from "@/features/map-view/logic-edits";
import {
  closePaint,
  NO_PAINT,
  paintNow,
  setPaint,
  withSquares,
} from "@/features/map-view/paint-tool";
import { usePanelStore } from "@/features/map-view/panel-store";
import { useRooms } from "@/features/map-view/rooms-data";
import { drawnAs, said } from "@/features/map-view/zone-save";
import { call } from "@/lib/api";
import { count } from "@/lib/format";
import { ringsOf } from "@/lib/map/rings";
import { toast } from "@/lib/toast";
import type { Gap } from "@/stores/moments-pages";
import { useShell } from "@/stores/shell";
import type { PaintMesh } from "./paint-mesh";
import { readBody } from "./squares";
import { shapeOf } from "./use-picked-zone";

/** Props for {@link GapsLayer}. */
interface GapsLayerProps {
  mesh: PaintMesh;
  area: string;
  map: string;
  floor: string | null;
  /** The state it's in. */
  shown: MapShown;
}

/** While Close gaps is out, the ground each zone would take, and its save. */
export function GapsLayer({ mesh, map, ...props }: GapsLayerProps) {
  const on = useShell((s) => s.pages?.paint?.tool === "gaps");

  if (!on) return null;

  return (
    <>
      <Read map={map} {...props} />
      <Drawn mesh={mesh} />
      <Save map={map} />
    </>
  );
}

/** How long the sliders have to rest before the gaps are read, in ms. */
const REST = 250;

/** How many numbers a square is. */
const SQUARE = 7;

/** The zones on `floor`, or on every floor, with their shapes. */
const zonesOn = (rooms: DevRoom[], floor: string | null) =>
  rooms.flatMap((zone) => {
    const shape = shapeOf(zone);
    const here = !floor || !zone.floor || zone.floor === floor;
    return shape && here ? [{ zone, shape }] : [];
  });

/** Reads the ground between the zones, again as the sliders or the zones
 * change. */
function Read({ area, map, floor, shown }: Omit<GapsLayerProps, "mesh">) {
  const wide = useShell((s) => s.pages?.paint?.wide) ?? 0;
  const fill = useShell((s) => s.pages?.paint?.fill) ?? 0;

  const rooms = useRooms(map);

  const all = rooms.status === "ok" ? rooms.data.rooms : null;

  useEffect(() => {
    if (!all || paintNow()?.savingAll) return;
    let live = true;
    setPaint({ gaps: undefined });
    const read = async () => {
      const zones = zonesOn(all, floor);
      const asked = zones.map(({ zone, shape }) => ({
        shape,
        grows: zone.drawn,
      }));
      const { at, each, outlines } = await atWork("Finding gaps", () =>
        call(commands.mapGaps(area, shown, asked, wide, fill)),
      );
      const body = await readBody(at);
      let from = 0;
      const gaps = zones.flatMap(({ zone }, i): Gap[] => {
        const to = from + (each[i] ?? 0) * SQUARE;
        const { painted } = withSquares(NO_PAINT, body.slice(from, to));
        from = to;
        const made = outlines[i];
        if (!made) return [];
        const rings = ringsOf(made.rings, made.heights);
        return [{ zone, squares: painted, rings }];
      });
      if (live) setPaint({ gaps });
    };
    const soon = setTimeout(() => void read().catch(toast.error), REST);
    return () => {
      live = false;
      clearTimeout(soon);
    };
  }, [area, floor, shown, wide, fill, all]);

  return null;
}

/** Draws what each zone takes, in a colour of its own. */
function Drawn({ mesh }: Pick<GapsLayerProps, "mesh">) {
  const gaps = useShell((s) => s.pages?.paint?.gaps);

  useEffect(() => {
    mesh.drafts((gaps ?? []).map((g) => g.squares));
  }, [mesh, gaps]);

  useEffect(() => () => mesh.drafts([]), [mesh]);

  return null;
}

/** `gaps` as the save takes them. */
const outlinesOf = (map: string, gaps: Gap[]) =>
  gaps.map(({ zone, rings }) => ({
    zone: zone.part,
    outline: drawnAs({ map, leaf: zone.leaf, floor: zone.floor }, rings),
  }));

/** Saves the zones' new outlines once that's asked for, as one save. */
function Save({ map }: Pick<GapsLayerProps, "map">) {
  const asked = useShell((s) => s.pages?.paint?.savingAll);

  const panel = usePanelStore();

  const save = useEffectEvent(async () => {
    const gaps = paintNow()?.gaps ?? [];
    if (gaps.length === 0) return;
    const zones = count(gaps.length, "zone");
    const sorted = await inTurn(
      () => call(commands.devOutlineZones(outlinesOf(map, gaps))),
      `Saving ${zones}`,
    );
    closePaint();
    const done = `Closed the gaps of ${zones}`;
    offerUndo(panel, said(panel, done, sorted, gaps.length), sorted.version);
    await settled(panel, sorted.version);
  });

  useEffect(() => {
    if (!asked) return;
    save()
      .catch(toast.error)
      .finally(() => {
        if (paintNow()?.savingAll) setPaint({ savingAll: undefined });
      });
  }, [asked]);

  return null;
}
