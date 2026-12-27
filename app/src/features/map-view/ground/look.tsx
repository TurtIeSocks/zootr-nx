import { useEffect } from "react";
import type { Area, GroundFloor, MapState } from "@/bindings";
import { useAllFloors } from "@/features/map-view/shown-levels";
import { useMapShown } from "@/features/map-view/use-map-shown";
import { useWays } from "@/features/map-view/use-ways";
import type { Box, Level } from "@/lib/map/levels";
import { useLoad } from "@/lib/use-load";
import { useShell } from "@/stores/shell";
import { useUi } from "@/stores/ui";
import { loadThere, thereKey } from "./load";
import { bandOf, within } from "./mesh";
import type { Stage } from "./stage";
import { useArt } from "./use-art";
import { useBase, useTop } from "./use-ends";
import { useSkins } from "./use-skins";

/** Props for {@link Look}. */
interface LookProps {
  state: MapState;
  level: Level;
  area: Area;
  frame: Box;
  stage: Stage;
  /** The ground `stage` has, by its key: a new one each time. */
  drawn: { key: string };
  /** The key of the ground to show, which may still be on its way. */
  ground: string;
  /** Its floors, in a dungeon. */
  floors: GroundFloor[];
}

/** Draws the ground on `stage` as the Debug menu and the floor picker say. */
export function Look({
  state,
  level,
  area,
  frame,
  stage,
  drawn,
  ground,
  floors,
}: LookProps) {
  const look = useUi((s) => s.mapGroundLook);
  const lines = useUi((s) => s.mapGroundLines);
  const water = useUi((s) => s.mapGroundWater);
  const unseen = useUi((s) => s.mapGroundUnseen);
  const hills = useUi((s) => s.mapGroundHills);
  const picked = useShell((s) => s.pages?.mapCut?.[area.name]);

  const all = useAllFloors();
  const shown = useMapShown(state, level);
  const ways = useWays(state, level);

  const art = useArt(area, level, frame, ways);
  const skins = useSkins(area, drawn.key);
  const told = useLoad(loadThere, thereKey(ground, shown), true);

  const band = bandOf(floors, all ? null : level.floor);

  const high = useTop(band);
  const low = useBase(band);

  const { at } = band;
  // One picked on another floor would hide all of this one.
  const cut = within({ low, high }, picked);
  // What's there of another ground says nothing of this one.
  const there =
    told.status === "ok" && told.data.ground === drawn.key ? told.data : null;

  // biome-ignore lint/correctness/useExhaustiveDependencies: `drawn` says the stage has another ground
  useEffect(() => {
    // Without its art, an area would show its hills for a moment.
    if (!there || art === undefined) return;
    const parts = { look, lines, water, unseen, hills };
    stage.set({ there, art, skins, cut, band: { at, low, high }, ...parts });
  }, [
    stage,
    drawn,
    there,
    art,
    skins,
    cut,
    at,
    low,
    high,
    look,
    lines,
    water,
    unseen,
    hills,
  ]);

  return null;
}
