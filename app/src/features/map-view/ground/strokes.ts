import {
  commands,
  type MapPaint,
  type MapShape,
  type MapShown,
} from "@/bindings";
import {
  beginPaint,
  metresOf,
  nearestOf,
  paintNow,
  setPaint,
  without,
  withSquares,
} from "@/features/map-view/paint-tool";
import type { Point } from "@/lib/map/levels";
import { toast } from "@/lib/toast";
import { readSquares } from "./squares";

/** Fills and strokes on area `area`'s ground while `shown`. They stay out of
 * `zones`. */
export function openStrokes(
  area: string,
  shown: MapShown,
  zones: () => MapShape[],
) {
  /** Where the stroke has got to, and where it goes next. */
  let last: Point | null = null;
  let next: Point | null = null;
  let busy = false;
  let drawing = false;
  let live = true;

  /** The squares painted from `from`, by the brush drawn on to `to`. */
  const squares = async (from: Point, to: MapPaint["to"]) => {
    const now = paintNow();
    if (!now) return new Float32Array();
    return readSquares(
      commands.mapPaint(area, shown, {
        from: [...from],
        to,
        step: now.step,
        // A brush goes where it's drawn.
        shore: now.shore && !to,
        zones: now.apart ? zones() : [],
      }),
    );
  };

  /** How many squares the fill or stroke has left out. */
  let out = 0;

  const add = (body: Float32Array) => {
    const now = paintNow();
    if (!live || !now) return;
    const { painted, left } = withSquares(now.painted, body);
    out += left;
    setPaint({ painted });
  };

  /** Says what was left out, once the fill or stroke is over. */
  const tell = () => {
    if (out > 0)
      toast.info(
        `Left out ${metresOf(out)} over or under what's painted: a zone has one floor at each spot`,
      );
    out = 0;
  };

  /** Draws the stroke on to where the pointer is, one piece at a time. */
  const go = async () => {
    if (busy) return;
    busy = true;
    try {
      while (live && last && next) {
        const to = next;
        next = null;
        const size = paintNow()?.size ?? 0;
        const body = await squares(last, [[to[0], to[2]], size]);
        add(body);
        // On from the floor it's on, whatever the pointer went over.
        last = nearestOf(body, to) ?? last;
      }
    } catch (e) {
      toast.error(e);
    } finally {
      busy = false;
      if (!drawing) tell();
    }
  };

  return {
    /** Fills the floor at `at`. */
    async fill(at: Point) {
      try {
        const body = await squares(at, null);
        if (!live) return;
        if (body.length === 0)
          return void toast.info("Link can't stand there: nothing to fill");
        beginPaint();
        add(body);
        tell();
      } catch (e) {
        toast.error(e);
      }
    },
    /** Starts a stroke at `at`. */
    start(at: Point) {
      beginPaint();
      drawing = true;
      last = next = at;
      void go();
    },
    /** Draws it on to `at`. */
    move(at: Point) {
      next = at;
      void go();
    },
    /** Ends it. */
    end() {
      drawing = false;
      if (!busy) tell();
    },
    /** Keeps how the paint stands, before an erase. */
    keep: beginPaint,
    /** Takes the paint off from `a` to `b`. */
    erase(a: Point, b: Point) {
      const now = paintNow();
      if (now) setPaint({ painted: without(now.painted, a, b, now.size) });
    },
    close() {
      live = false;
    },
  };
}

export type Strokes = ReturnType<typeof openStrokes>;
