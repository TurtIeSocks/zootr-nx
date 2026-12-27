import { create } from "zustand";
import { dotPath } from "zustand-dot";
import {
  type Abilities,
  commands,
  events,
  type MeasureClick,
  type Measured,
  type MeasureEnd,
} from "@/bindings";
import { call, keep, message, same } from "@/lib/api";
import type { Corner } from "@/lib/map/rings";
import { type Distance, distance, line, type Point } from "@/lib/measure";
import { once } from "@/stores/once";

/** An age of Link's, as the abilities are keyed. */
export type Age = keyof Abilities;

/** Where Link is, as the window's own poll last read it. */
export interface Live extends Omit<MeasureEnd, "at"> {
  child: boolean;
  /** Empty while he can't be read. */
  at: Point;
}

/** What a map shows, which a place clicked on it is on. */
export interface Sheet extends Omit<MeasureEnd, "at"> {
  /** It shows the child's map. */
  child: boolean;
}

/** The measuring tool: the measurement every window shares, and what this
 * window makes of it. */
interface Measure {
  /** The measurement, as the backend holds it. */
  now: Measured | null;
  /** The ruler as this window's map draws it, until the backend has it:
   * its second end after the pointer, or an end dragged. */
  draft: Measured | null;
  /** The draft waits on its second click. */
  placing: boolean;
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
      draft: null,
      placing: false,
      live: null,
      rows: null,
      age: null,
      busy: false,
    }),
  ),
);

/** Takes the measurement as the backend now has it, over any draft. A new
 * start goes back to Link's own age. A ruler's end dragged doesn't. */
function take(now: Measured | null) {
  const was = useMeasure.getState().now;
  if (!now?.drawn && !same(was?.from, now?.from))
    useMeasure.setPath("age", null);
  useMeasure.setPath("now", keep(now));
  useMeasure.setState({ draft: null, placing: false });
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
/** Drops the measurement, drawn or not. */
export function clear() {
  useMeasure.setState({ draft: null, placing: false });
  return send(commands.measureClear);
}

/** A place on the map as its x, y (up) and z: no y on the flat map. */
const up = ([x, z, y]: Corner): MeasureEnd["at"] => [x, y ?? null, z];

const placed = ({ map, floor, room }: Sheet, at: Corner): MeasureEnd => ({
  map,
  at: up(at),
  floor,
  room,
});

const clicked = ({ at, floor, room }: MeasureEnd): MeasureClick => ({
  at,
  floor,
  room,
});

/** Hands the draft over, once it has both ends. */
function draw({ map, child, from, to }: Measured) {
  if (to)
    void send(() =>
      commands.measureDraw(map, child, clicked(from), clicked(to)),
    );
}

/** A click of the ruler: its first end, then its second, on the same map.
 * Another starts over. */
export function place(sheet: Sheet, at: Corner) {
  const { draft, placing } = useMeasure.getState();
  const end = placed(sheet, at);
  if (placing && draft?.map === sheet.map) return draw({ ...draft, to: end });
  const { map, child } = sheet;
  useMeasure.setState({
    draft: { map, child, drawn: true, from: end, to: null },
    placing: true,
    age: null,
  });
}

/** Takes the ruler's first click back. */
export const unplace = () =>
  useMeasure.setState({ draft: null, placing: false });

/** The pointer goes over the map: the ruler waiting on its second end runs
 * there. */
export function aim(sheet: Sheet, at: Corner) {
  const { draft, placing } = useMeasure.getState();
  if (placing && draft?.map === sheet.map)
    useMeasure.setPath("draft", { ...draft, to: placed(sheet, at) });
}

/** Drags one of the ruler's ends to `at`, on the floor `on` says, given the
 * one it was on. {@link release} keeps it. */
export function drag(
  which: "from" | "to",
  at: Corner,
  on: (floor: string | null) => string | null = (floor) => floor,
) {
  const s = useMeasure.getState();
  const was = shown(s);
  const end = was?.[which];
  if (was && end)
    useMeasure.setPath("draft", {
      ...was,
      [which]: { ...end, at: up(at), floor: on(end.floor) },
    });
}

/** Lets a dragged end go where it is. */
export function release() {
  const { draft } = useMeasure.getState();
  if (draft) draw(draft);
}

/** The ruler is put away, and a measurement it drew with it. One from the
 * game stays. */
export function putAway() {
  unplace();
  if (useMeasure.getState().now?.drawn) void clear();
}

/** Whether a measurement is running in the game. */
export const useRunning = () =>
  useMeasure((s) => s.draft === null && s.now !== null && s.now.to === null);

/** The measurement to show: this window's draft over the shared one. */
export const shown = ({ now, draft }: Pick<Measure, "now" | "draft">) =>
  draft ?? now;

/** Where the measurement starts, or null with none. */
export const startOf = (s: Measure) => shown(s)?.from ?? null;

/** Where the measurement ends: where it stopped, or where Link is while it
 * runs. Null with none, while he can't be read on its map, or before the
 * ruler's second end is known. */
export function endOf(s: Measure): Omit<Live, "child"> | null {
  const m = shown(s);
  if (!m) return null;
  if (m.to || m.drawn) return m.to;
  // The map draws some maps on another's picture, and names that one.
  const { live } = s;
  return live && [m.map, m.from.map].includes(live.map) ? live : null;
}

/** How far the measurement goes, or null while that can't be said. */
export function useDistance(): Distance | null {
  const from = useMeasure((s) => startOf(s)?.at);
  const to = useMeasure((s) => endOf(s)?.at);

  return from && to ? distance(from, to) : null;
}

/** The measurement as one line of text, or null while its distance can't
 * be said. */
export function asLine(): string | null {
  const s = useMeasure.getState();
  const m = shown(s);
  const to = endOf(s);
  const d = m && to && distance(m.from.at, to.at);
  return d && line(m, m.from.at, to.at, d);
}

/** The age whose abilities show: the one picked, or Link's. */
export function useAge(): Age {
  const picked = useMeasure((s) => s.age);
  const child = useMeasure((s) => shown(s)?.child ?? s.live?.child ?? true);

  return picked ?? (child ? "child" : "adult");
}
