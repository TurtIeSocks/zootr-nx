import type { Ability } from "@/bindings";
import type { Point } from "@/lib/map/levels";
import type { Corner } from "@/lib/map/rings";
import { type Distance, reachAlong } from "@/lib/measure";

/** A mark across the line where an ability's reach ends. */
export interface Tick {
  id: string;
  name: string;
  /** How far along the ground, in m. */
  at: number;
  /** Where logic stops counting on it, where that's nearer. */
  counts: number | null;
}

/** A label, midway between the first and last of the ticks it names. */
export interface Label {
  at: number;
  text: string;
}

/** The ticks of the abilities in `shown` along `d`, nearest first. */
export const ticksOf = (
  rows: Ability[],
  shown: string[],
  d: Distance,
): Tick[] =>
  rows
    .flatMap((row) => {
      const at = shown.includes(row.id) ? reachAlong(row, d) : null;
      const { id, name, counts } = row;
      return at === null ? [] : [{ id, name, at, counts }];
    })
    .sort((a, b) => a.at - b.at);

/** The line from `a` to `b`, run on past its end: on the level there, or it
 * would soar off a cliff. */
export function runOf(a: Point, b: Point) {
  const [dx, dy, dz] = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
  const flat = Math.hypot(dx, dz);

  /** The point `m` along the ground. */
  const at = (m: number): Point => {
    const k = m / flat;
    return [a[0] + dx * k, a[1] + dy * Math.min(k, 1), a[2] + dz * k];
  };

  return {
    at,
    /** What it runs through from `m` to `n` along the ground. */
    part: (m: number, n: number) =>
      [m, ...(m < flat && flat < n ? [flat] : []), n].map(at),
  };
}

/** A letter's width and a line's height, as shares of the text's size. */
const LETTER = 0.55;
const LINE = 1.3;

/** Whether a line going `turn` (radians) is steep, so its labels go beside
 * it, not over it. */
export const steep = (turn: number) => Math.abs(Math.sin(turn)) > Math.SQRT1_2;

/** The labels for `ticks`, nearest first, in text of `size` m along a line
 * going `turn` (radians): ticks nearer than their labels have room for
 * share one. Over the line a label takes its width, beside a steep one its
 * height. A shared label is wider, so it's held to the one before it
 * again. */
export function labelsOf(ticks: Tick[], size: number, turn: number): Label[] {
  const room = (text: string) =>
    steep(turn)
      ? (LINE * size) / Math.abs(Math.sin(turn))
      : (text.length * LETTER * size) / Math.abs(Math.cos(turn));
  const mid = (l: Shared) => (l.from + l.to) / 2;
  const out: Shared[] = [];
  for (const { at, name } of ticks) {
    let next: Shared = { from: at, to: at, text: name };
    for (
      let last = out.at(-1);
      last && mid(next) - mid(last) < (room(last.text) + room(next.text)) / 2;
      last = out.at(-1)
    ) {
      out.pop();
      next = { from: last.from, to: at, text: `${last.text}, ${next.text}` };
    }
    out.push(next);
  }
  return out.map((l) => ({ at: mid(l), text: l.text }));
}

/** A label being made: its first and last tick, and their names. */
interface Shared {
  from: number;
  to: number;
  text: string;
}

/** A label on the picture. */
export interface Name {
  text: string;
  x: number;
  y: number;
  /** It goes beside the line, not over it. */
  beside: boolean;
}

/** The labels for `ticks`, which show at `places`, in text of `size` along
 * the line from `start`: over a flat one, right of a steep one. */
export function namesOf(
  ticks: Tick[],
  start: Corner,
  places: Corner[],
  size: number,
): Name[] {
  const [x, y] = places.at(-1) ?? start;
  const turn = Math.atan2(y - start[1], x - start[0]);
  const beside = steep(turn);
  const line = [start, ...places];
  let far = 0;
  const fars = line.map((p, i) => {
    const was = line[i - 1] ?? p;
    far += Math.hypot(p[0] - was[0], p[1] - was[1]);
    return far;
  });
  const shown = ticks.map((t, i) => ({ ...t, at: fars[i + 1] ?? 0 }));
  return labelsOf(shown, size, turn).map(({ at, text }) => {
    const i = Math.max(
      fars.findIndex((f) => f >= at),
      1,
    );
    const [p, q] = [line[i - 1] ?? start, line[i] ?? start];
    const [m, n] = [fars[i - 1] ?? 0, fars[i] ?? 0];
    const k = n > m ? (at - m) / (n - m) : 0;
    return {
      text,
      x: p[0] + (q[0] - p[0]) * k + (beside ? size : 0),
      y: p[1] + (q[1] - p[1]) * k - (beside ? 0 : size * 1.2),
      beside,
    };
  });
}
