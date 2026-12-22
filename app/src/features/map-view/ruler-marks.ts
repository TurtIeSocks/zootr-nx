import type { Ability } from "@/bindings";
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
