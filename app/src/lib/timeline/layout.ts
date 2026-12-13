import { commands, type Moment } from "@/bindings";
import { call } from "@/lib/api";

/** A gap between two moments over this many seconds is a break. */
export const BREAK = 15 * 60;

/** One line of the timeline. */
export type Line =
  | {
      kind: "moment";
      moment: Moment;
      /** Seconds since the first moment, breaks left out. */
      elapsed: number;
    }
  /** A pause: how long, in seconds. */
  | { kind: "break"; seconds: number; key: string };

/** The timeline's lines, how many checks it holds, and its length in
 * seconds, breaks left out. */
export interface Laid {
  rows: Line[];
  checks: number;
  length: number;
}

/** `moments` (all with times, oldest first) as lines, the area loads left
 * out unless `areas`. Elapsed times and breaks come from every moment, so
 * hiding the area loads changes neither: a break between two hidden rows
 * shows before the next one drawn. */
export function lay(moments: Moment[], areas: boolean): Laid {
  const rows: Line[] = [];
  let first: number | undefined;
  let last = 0;
  let skipped = 0;
  let pending = 0;
  let checks = 0;
  for (const moment of moments) {
    if (moment.time === null) continue;
    const gap = first === undefined ? 0 : moment.time - last;
    first ??= moment.time;
    if (gap > BREAK) {
      skipped += gap;
      pending += gap;
    }
    last = moment.time;
    if (moment.what.kind === "check") checks++;
    else if (!areas) continue;
    if (pending) {
      rows.push({ kind: "break", seconds: pending, key: `break ${last}` });
      pending = 0;
    }
    rows.push({
      kind: "moment",
      moment,
      elapsed: moment.time - first - skipped,
    });
  }
  return {
    rows,
    checks,
    length: first === undefined ? 0 : last - first - skipped,
  };
}

/** Seconds as "1:42:10". */
export function elapsed(seconds: number): string {
  const h = Math.floor(seconds / 3600);
  const m = Math.floor((seconds % 3600) / 60);
  const s = seconds % 60;
  return `${h}:${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
}

/** Seconds as "2 h 10 m", the hours left off under one. */
export function span(seconds: number): string {
  const h = Math.floor(seconds / 3600);
  const m = Math.floor((seconds % 3600) / 60);
  return [h && `${h} h`, (m || !h) && `${m} m`].filter(Boolean).join(" ");
}

/** Loads seed `id`'s timeline: the Timeline page's and Latest finds'. */
export const loadTimeline = ({ id }: { id: number }) =>
  call(commands.timeline(id));
