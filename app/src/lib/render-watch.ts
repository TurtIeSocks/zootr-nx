import * as ap from "@/stores/ap";
import * as appLog from "@/stores/app-log";
import * as checks from "@/stores/checks";
import * as config from "@/stores/config";
import * as dev from "@/stores/dev";
import { useRunDrafts } from "@/stores/draft";
import * as items from "@/stores/items";
import * as live from "@/stores/live";
import * as runs from "@/stores/runs";
import * as seeds from "@/stores/seeds";
import { useShell } from "@/stores/shell";
import { useUi } from "@/stores/ui";
import * as update from "@/stores/update";

/** How many writes to one part of a store, or commits of one window, in a
 * second before it's called a storm. A page that redraws itself is loud long
 * before it is slow, and a freeze reported second-hand is otherwise a guess
 * about which of a hundred subscriptions did it. */
const LIMIT = 30;
const SECOND = 1000;

/** Each thing watched, and how many beats it made in the current second. */
const beats = new Map<string, { at: number; n: number }>();

/** What has beaten most, for a console that has to be read by hand. */
const worstBeats = () =>
  [...beats.entries()]
    .sort((a, b) => b[1].n - a[1].n)
    .slice(0, 8)
    .map(([what, run]) => `${what}: ${run.n}`);

/** One beat of one thing. Says so once per storm, not once per beat, and
 * names what else was beating so the cause can be read off the console. */
function beat(what: string) {
  const now = Date.now();
  const last = beats.get(what);
  const run =
    !last || now - last.at > SECOND
      ? { at: now, n: 1 }
      : { at: last.at, n: last.n + 1 };
  beats.set(what, run);
  if (run.n === LIMIT)
    console.error(
      `render watch: ${what} beat ${LIMIT} times in a second. Busiest now: ${worstBeats().join(", ")}`,
    );
}

/** Whether this build watches at all: a dev build, and never a test. Vite
 * settles both, so a built app drops the whole instrument. */
export const watching = () =>
  import.meta.env.DEV && import.meta.env.MODE !== "test";

/** A store, subscribed to only to see which of its parts a write moved. Each
 * store has its own state type, so the listener takes `unknown` and the two
 * states are read as records. */
type Watched = {
  subscribe: (listener: (next: unknown, prev: unknown) => void) => () => void;
};

const STORES: [string, Watched][] = [
  ["ui", useUi],
  ["checks", checks.useChecks],
  ["seeds", seeds.useSeeds],
  ["runs", runs.useRuns],
  ["items", items.useItems],
  ["config", config.useConfig],
  ["live", live.useLive],
  ["dev", dev.useDev],
  ["ap", ap.useAp],
  ["appLog", appLog.useAppLog],
  ["update", update.useUpdate],
  ["shell", useShell],
  ["runDrafts", useRunDrafts],
];

/** Names every part of every store that a write moved, and every commit of
 * this window. Dev only: `main.tsx` drops it from a built app. */
export function startRenderWatch() {
  for (const [name, store] of STORES) {
    store.subscribe((next, prev) => {
      const moved = next as Record<string, unknown>;
      const was = prev as Record<string, unknown>;
      for (const key of Object.keys(moved)) {
        if (!Object.is(moved[key], was[key])) beat(`${name}.${key}`);
      }
    });
  }
}

/** One commit of this window's tree, counted beside the writes. A commit
 * storm with no write storm behind it is a component redrawing itself. */
export const watchCommit = () => beat("commit");
