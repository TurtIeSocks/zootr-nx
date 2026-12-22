import { create } from "zustand";
import { dotPath } from "zustand-dot";
import { type Abilities, commands, events, type Measured } from "@/bindings";
import { call, keep, message, same } from "@/lib/api";
import { type Distance, distance, line, type Point } from "@/lib/measure";
import { once } from "@/stores/once";

/** An age of Link's, as the abilities are keyed. */
export type Age = keyof Abilities;

/** Where Link is, as the window's own poll last read it. */
export interface Live {
  map: string;
  child: boolean;
  /** Empty while he can't be read. */
  at: Point;
}

/** The measuring tool: the measurement every window shares, and what this
 * window makes of it. */
interface Measure {
  /** The measurement, as the backend holds it. */
  now: Measured | null;
  /** Where Link is: null with no game to read. */
  live: Live | null;
  /** What Link's abilities reach, once read. */
  rows: Abilities | null;
  /** The age picked, or null for Link's at the start. */
  age: Age | null;
  /** A start, a stop or a clear is out. */
  busy: boolean;
  /** Why the last one failed. */
  error?: string;
}

/** The measuring tool's store. Start it with {@link init}. */
export const useMeasure = create<Measure>()(
  dotPath(
    (): Measure => ({
      now: null,
      live: null,
      rows: null,
      age: null,
      busy: false,
    }),
  ),
);

/** Takes the measurement as the backend now has it. A new start goes back
 * to Link's own age. */
function take(now: Measured | null) {
  const was = useMeasure.getState().now;
  if (!same(was?.from, now?.from)) useMeasure.setPath("age", null);
  useMeasure.setPath("now", keep(now));
}

const started = once(async () => {
  // Listen first: a change while the first read is out is the newer one.
  let told = false;
  const unlisten = await events.measureChanged.listen(({ payload }) => {
    told = true;
    take(payload);
  });
  const [now, rows] = await Promise.all([
    commands.measured(),
    commands.abilities(),
  ]);
  if (!told) take(now);
  useMeasure.setPath("rows", rows);
  return unlisten;
});

export const { init, stop } = started;

/** Hands over where Link is, from the window's own poll. */
export const feed = (live: Live | null) =>
  useMeasure.setPath("live", keep(live));

/** Sends one change, saying why if it's refused. The measurement comes
 * back through the event, as every window's does. */
async function send(req: () => ReturnType<typeof commands.measureStart>) {
  if (useMeasure.getState().busy) return;
  useMeasure.setState({ busy: true, error: undefined });
  try {
    await call(req());
  } catch (e) {
    useMeasure.setPath("error", message(e));
  } finally {
    useMeasure.setPath("busy", false);
  }
}

/** Starts where Link stands. */
export const begin = () => send(commands.measureStart);
/** Stops where Link stands. */
export const end = () => send(commands.measureStop);
/** Drops the measurement. */
export const clear = () => send(commands.measureClear);

/** Whether a measurement is running. */
export const useRunning = () =>
  useMeasure((s) => s.now !== null && s.now.to === null);

/** Where the measurement ends: where it stopped, or where Link is while it
 * runs. Null with none, or while he can't be read on its map. */
const endOf = ({ now, live }: Measure) =>
  now && (now.to ?? (live?.map === now.map ? live.at : null));

/** How far the measurement goes, or null while that can't be said. */
export function useDistance(): Distance | null {
  const from = useMeasure((s) => s.now?.from);
  const to = useMeasure(endOf);

  return from && to ? distance(from, to) : null;
}

/** The measurement as one line of text, or null while its distance can't
 * be said. */
export function asLine(): string | null {
  const s = useMeasure.getState();
  const to = endOf(s);
  const d = s.now && to && distance(s.now.from, to);
  return d && line(s.now as Measured, to, d);
}

/** The age whose abilities show: the one picked, or Link's. */
export function useAge(): Age {
  const picked = useMeasure((s) => s.age);
  const child = useMeasure((s) => s.now?.child ?? s.live?.child ?? true);

  return picked ?? (child ? "child" : "adult");
}
