import { useEffect, useEffectEvent } from "react";
import { commands, type MapPaintOutline, type MapShown } from "@/bindings";
import { atWork } from "@/features/map-view/at-work";
import {
  cutOf,
  draftsOf,
  draftsOn,
  draftsShown,
  dropDrafts,
  onMap,
  staleDrafts,
} from "@/features/map-view/drafts";
import { useGameRooms } from "@/features/map-view/game-rooms-data";
import { offerUndo } from "@/features/map-view/logic-edits";
import {
  closePaint,
  NO_PAINT,
  paintNow,
  setPaint,
} from "@/features/map-view/paint-tool";
import { usePanelStore } from "@/features/map-view/panel-store";
import { homeAt } from "@/features/map-view/room-under";
import { useRooms } from "@/features/map-view/rooms-data";
import { useAllFloors } from "@/features/map-view/shown-levels";
import { floorOn, useView3d } from "@/features/map-view/view-3d";
import { drawZones, type NewZone } from "@/features/map-view/zone-save";
import { call } from "@/lib/api";
import { count } from "@/lib/format";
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

/** While the auto paint is out, its drafts of the whole map, worked out once
 * that's asked for. They stay while another tool is out, but not on another
 * ground. */
export function DraftsLayer(props: DraftsLayerProps) {
  const on = useShell((s) => s.pages?.paint?.tool === "auto");

  const rooms = useRooms(props.map);

  const { area, shown } = props;

  const zones = rooms.status === "ok" ? rooms.data.rooms : null;

  // biome-ignore lint/correctness/useExhaustiveDependencies: The ground says when.
  useEffect(() => dropDrafts, [area, shown]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: The zones say when.
  useEffect(() => staleDrafts, [zones]);

  if (!on) return null;

  return (
    <>
      <Read {...props} />
      <OnFloor floor={props.floor} />
      <Drawn mesh={props.mesh} />
      <SaveAll {...props} />
    </>
  );
}

/** The next drafting's id, which a stop names. */
let next = 0;

/** Works the drafts out, until it's told to stop or put away. One asked for
 * before the map's zones are read waits for them. */
function Read({ area, map, shown, picture, frame }: DraftsLayerProps) {
  const asked = useShell((s) => s.pages?.paint?.drafting);

  const rooms = useRooms(map);

  const view = useView3d();

  const read = useEffectEvent(async (id: number) => {
    const now = paintNow();
    if (rooms.status === "error") throw new Error(rooms.error);
    if (!now || rooms.status !== "ok") return null;
    const cut = cutOf(now);
    const { step, shore: swum, fill, jumps } = cut;
    const zones = cut.apart ? othersOf(rooms.data.rooms) : [];
    const { at, each } = await atWork("Drafting zones", () =>
      call(
        commands.mapDrafts(area, shown, { step, swum, fill, jumps, zones }, id),
      ),
    );
    const drafts = draftsOf(each, await readBody(at), view?.floorAt);
    const drawn = picture && (await drawnOn(picture, frame));
    return {
      drafts: drawn ? onMap(drafts, drawn) : drafts,
      cut,
      // Those picked were of the drafts before.
      painted: NO_PAINT,
      past: [],
    };
  });

  const ready = rooms.status !== "loading";

  useEffect(() => {
    if (!asked || !ready) return;
    const id = next++;
    let live = false;
    // Put away before it starts, it's still asked for.
    const start = setTimeout(() => {
      live = true;
      read(id)
        .then((made) => live && made && setPaint(made))
        .catch((e) => live && toast.error(e))
        .finally(() => {
          if (!live) return;
          // It's done, so there's nothing to stop.
          live = false;
          setPaint({ drafting: undefined });
        });
    });
    return () => {
      clearTimeout(start);
      if (!live) return;
      live = false;
      void commands.mapDraftsStop(id);
      // Another tool taken out stops it too.
      setPaint({ drafting: undefined });
    };
  }, [asked, ready]);

  return null;
}

/** Keeps to the drafts of the dungeon floor picked, or with every floor
 * shown to none of them. */
function OnFloor({ floor }: Pick<DraftsLayerProps, "floor">) {
  const all = useAllFloors();

  useEffect(() => draftsOn(all ? null : floor), [all, floor]);

  return null;
}

/** Draws them. */
function Drawn({ mesh }: Pick<DraftsLayerProps, "mesh">) {
  const drafts = useShell((s) => s.pages?.paint?.drafts);
  const least = useShell((s) => s.pages?.paint?.least) ?? 0;
  const full = useShell((s) => s.pages?.paint?.full) ?? false;
  const floor = useShell((s) => s.pages?.paint?.floor);

  useEffect(() => {
    const shown = draftsShown({ drafts, least, full, floor });
    mesh.drafts(shown.map((d) => d.squares));
  }, [mesh, drafts, least, full, floor]);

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
    const made = await atWork("Shaping zones", () =>
      call(commands.mapDraftOutlines(area, shown, squares, others)),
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
    const text = `Saved ${count(fresh.length, "new zone")}${rest}`;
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
