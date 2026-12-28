import { useEffect, useEffectEvent } from "react";
import { commands, type MapPaintOutline, type MapShown } from "@/bindings";
import { atWork } from "@/features/map-view/at-work";
import { draftsOf, draftsShown, onMap } from "@/features/map-view/drafts";
import { useGameRooms } from "@/features/map-view/game-rooms-data";
import { offerUndo } from "@/features/map-view/logic-edits";
import { closePaint, paintNow, setPaint } from "@/features/map-view/paint-tool";
import { usePanelStore } from "@/features/map-view/panel-store";
import { homeAt } from "@/features/map-view/room-under";
import { useRooms } from "@/features/map-view/rooms-data";
import { floorOn, useView3d } from "@/features/map-view/view-3d";
import { drawZones, type NewZone } from "@/features/map-view/zone-save";
import { call } from "@/lib/api";
import type { Box } from "@/lib/map/levels";
import { ringsOf } from "@/lib/map/rings";
import { toast } from "@/lib/toast";
import type { PaintMoments } from "@/stores/moments-pages";
import { useShell } from "@/stores/shell";
import { drawnOn } from "./art";
import type { PaintMesh } from "./paint-mesh";
import { readBody } from "./squares";
import { othersOf } from "./use-picked-zone";

/** Props for {@link DraftsLayer}. */
interface DraftsLayerProps {
  mesh: PaintMesh;
  area: string;
  map: string;
  floor: string | null;
  /** The dungeon shown, by its picture, or empty off a dungeon. */
  dungeon: string;
  /** The state it's in. */
  shown: MapShown;
  /** The area's picture, none in a dungeon, and where it reaches. */
  picture: string | null;
  frame: Box;
}

/** While the auto paint is out, its drafts of the whole map, read again as
 * how it cuts them changes. */
export function DraftsLayer(props: DraftsLayerProps) {
  const on = useShell((s) => s.pages?.paint?.tool === "auto");

  if (!on) return null;

  return (
    <>
      <Read {...props} />
      <Drawn mesh={props.mesh} />
      <SaveAll {...props} />
    </>
  );
}

/** How long the cut has to stay the same before it's read, in ms. */
const REST = 250;

/** Reads the drafts. */
function Read({ area, map, shown, picture, frame }: DraftsLayerProps) {
  const step = useShell((s) => s.pages?.paint?.step) ?? 0;
  const shore = useShell((s) => s.pages?.paint?.shore) ?? false;
  const apart = useShell((s) => s.pages?.paint?.apart) ?? false;

  const rooms = useRooms(map);

  const zones = rooms.status === "ok" ? rooms.data.rooms : null;

  useEffect(() => {
    // A save of them changes the zones they stay out of.
    if (!zones || paintNow()?.savingAll) return;
    let live = true;
    setPaint({ drafts: undefined });
    const cut = { step, swum: shore, zones: apart ? othersOf(zones) : [] };
    const read = async () => {
      const { at, each } = await atWork("Drafting zones", () =>
        call(commands.mapDrafts(area, shown, cut)),
      );
      const drafts = draftsOf(each, await readBody(at));
      const drawn = picture && (await drawnOn(picture, frame));
      if (live) setPaint({ drafts: drawn ? onMap(drafts, drawn) : drafts });
    };
    const soon = setTimeout(() => void read().catch(toast.error), REST);
    return () => {
      live = false;
      clearTimeout(soon);
    };
  }, [area, shown, step, shore, apart, zones, picture, frame]);

  return null;
}

/** Draws them. */
function Drawn({ mesh }: Pick<DraftsLayerProps, "mesh">) {
  const drafts = useShell((s) => s.pages?.paint?.drafts);
  const least = useShell((s) => s.pages?.paint?.least);
  const full = useShell((s) => s.pages?.paint?.full);

  useEffect(() => {
    const now = paintNow();
    // The three say when to draw them again.
    const some = drafts && least !== undefined && full !== undefined;
    mesh.drafts(some && now ? draftsShown(now).map((d) => d.squares) : []);
  }, [mesh, drafts, least, full]);

  useEffect(() => () => mesh.drafts([]), [mesh]);

  return null;
}

type Three = [number, number, number];

/** The squares of each draft shown, as the backend reads them. */
const squaresShown = (paint: PaintMoments) =>
  draftsShown(paint).map((d) =>
    [...d.squares.values()].map(([x = 0, y = 0, z = 0]): Three => [x, y, z]),
  );

/** `made` as new zones, each with the home `homeOf` gives its middle (x, z,
 * y), and why one had none. */
function housed(
  made: (MapPaintOutline | null)[],
  homeOf: (at: Three) => ReturnType<typeof homeAt>,
) {
  let nowhere: string | null = null;
  const fresh: NewZone[] = [];
  for (const m of made) {
    if (!m) continue;
    const [x = 0, y = 0, z = 0] = m.at.map((v) => v ?? 0);
    const home = homeOf([x, z, y]);
    if (typeof home === "string") nowhere ??= home;
    else
      fresh.push({ home, rings: ringsOf(m.rings, m.heights), at: [x, y, z] });
  }
  return { fresh, nowhere };
}

/** Saves every draft shown as a zone once that's asked for, as one save. */
function SaveAll({ area, map, floor, dungeon, shown }: DraftsLayerProps) {
  const asked = useShell((s) => s.pages?.paint?.savingAll);

  const rooms = useRooms(map);
  const drawn = useGameRooms(dungeon);

  const panel = usePanelStore();
  const view = useView3d();

  const save = useEffectEvent(async () => {
    const paint = paintNow();
    if (!paint || rooms.status !== "ok" || drawn.status !== "ok") return;
    const zones = rooms.data.rooms;
    const squares = squaresShown(paint);
    const others = paint.apart ? othersOf(zones) : [];
    const made = await call(
      commands.mapDraftOutlines(area, shown, squares, others),
    );
    const rings = dungeon ? drawn.data : null;
    const { fresh, nowhere } = housed(made, (at) =>
      homeAt(map, zones, rings, floorOn(view, at, floor), at),
    );
    if (fresh.length === 0) throw new Error(nowhere ?? "No drafts");
    const sorted = await drawZones(panel, fresh);
    closePaint();
    const left = squares.length - fresh.length;
    const rest = left > 0 ? `. Left out ${left}` : "";
    const text = `Saved ${fresh.length} new zones${rest}`;
    offerUndo(panel, text, sorted.version);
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
