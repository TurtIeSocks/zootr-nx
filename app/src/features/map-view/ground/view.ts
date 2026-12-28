import {
  commands,
  type GroundFloor,
  type MapLevel,
  type MapShown,
  type MapSpot,
} from "@/bindings";
import type { View3d } from "@/features/map-view/view-3d";
import { call } from "@/lib/api";
import { type Box, inside, type Point } from "@/lib/map/levels";
import { drape } from "./drapes";
import { openFollowers } from "./followers";
import { floorAt } from "./mesh";
import { HALF, under } from "./sight";
import type { Stage } from "./stage";
import { spotOf } from "./steer";
import { openTints, type Tint } from "./tints";
import { touch } from "./touch";

/** How much of the picture from each edge {@link OpenView.bring} keeps a
 * point out of. */
const EDGE = 0.1;

/** The 3D map's view, for what's drawn over it. */
export interface OpenView extends View3d {
  /** Moves over to `at` once it's near the picture's edge or out of it, and
   * in to `wide` m from top to bottom where more shows. */
  bring: (at: Point, wide?: number) => void;
  close: () => void;
}

/** Opens the view of area `area`'s ground while `shown` on `stage`, drawn
 * over `frame`: a dungeon's has `floors`. */
export function openView(
  stage: Stage,
  area: string,
  shown: MapShown,
  frame: Box,
  floors: GroundFloor[],
): OpenView {
  const followers = openFollowers(stage);
  const tints = openTints(stage, (shapes) => drape(area, shown, shapes));
  /** Where what stands for each tint is, and what keeps it there. */
  const stops = new Map<SVGGElement, () => void>();
  const put = ({ el }: Tint, at: Point) => {
    stops.get(el)?.();
    stops.set(
      el,
      followers.follow({
        el,
        draw: (to) => {
          const p = to(at);
          if (p) el.setAttribute("transform", `translate(${p[0]} ${p[1]})`);
        },
      }),
    );
  };
  const stopTouch = touch(stage, tints, put);
  const stand = heights(area, shown);

  return {
    follow: followers.follow,
    lay(el) {
      const laid = tints.lay(el);
      return {
        ...laid,
        drop() {
          laid.drop();
          stops.get(el)?.();
          stops.delete(el);
        },
      };
    },
    stand,
    spot(cx, cy, y) {
      const on = spotOf(stage, { clientX: cx, clientY: cy });
      const at =
        y === undefined
          ? stage.hit(on)?.at
          : under(stage.sight(), on, stage.aspect(), y);
      return at ? [at[0], at[2], at[1]] : null;
    },
    footing(cx, cy) {
      const at = stage.footing(spotOf(stage, { clientX: cx, clientY: cy }))?.at;
      return at ? [at[0], at[2], at[1]] : null;
    },
    floorAt: (y) => floorAt(floors, y)?.label ?? null,
    // About a pin's size on a map 250 m wide.
    metres: Math.max(frame[2] / 250, 1),
    bring(at, wide) {
      // Off the picture there's nothing to see round it.
      if (!inside(frame, at[0], at[2])) return;
      const s = stage.sight();
      const far = Math.min(s.far, wide ? wide / 2 / HALF : s.far);
      if (far < s.far) return stage.turn({ ...s, at, far });
      const p = stage.project(at);
      const { clientWidth: w, clientHeight: h } = stage.el;
      const middle: Box = [
        w * EDGE,
        h * EDGE,
        w * (1 - 2 * EDGE),
        h * (1 - 2 * EDGE),
      ];
      if (!p || !inside(middle, ...p)) stage.turn({ ...s, at });
    },
    close() {
      stopTouch();
      tints.close();
      followers.close();
    },
  };
}

/** Asks how high spots of `area` are while `shown`, those asked for together at once,
 * each only once. */
function heights(area: string, shown: MapShown) {
  const asked = new Map<string, Promise<number>>();
  let batch: { spots: MapSpot[]; answer: Promise<(number | null)[]> } | null =
    null;
  return (at: [number, number], on: MapLevel) => {
    const key = JSON.stringify([at, on]);
    const had = asked.get(key);
    if (had) return had;
    if (!batch) {
      const spots: MapSpot[] = [];
      batch = {
        spots,
        answer: Promise.resolve().then(() => {
          batch = null;
          return call(commands.mapHeights(area, shown, spots));
        }),
      };
    }
    const i = batch.spots.push({ at, on }) - 1;
    const y = batch.answer.then((all) => all[i] ?? Number.NaN);
    asked.set(key, y);
    return y;
  };
}
