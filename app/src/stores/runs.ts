import { create } from "zustand";
import { dotPath } from "zustand-dot";
import {
  commands,
  events,
  type Playthrough,
  type RunKind,
  type RunRow,
} from "@/bindings";
import { call, keep, message } from "@/lib/api";
import { forgetDraft } from "@/stores/draft";
import { once } from "@/stores/once";
import { useRoute } from "@/stores/route";
import { refresh, useSeeds } from "@/stores/seeds";

/** The playthroughs, as the backend lists them. */
interface Runs {
  /** The list has been read once. */
  loaded: boolean;
  rows: RunRow[];
  /** Why the last read failed, until one works. */
  error?: string;
}

/** The runs store. Start it with {@link init}. */
export const useRuns = create<Runs>()(
  dotPath((): Runs => ({ loaded: false, rows: [] })),
);

/** Reads the runs again. An unchanged list keeps its identity. */
export async function load() {
  try {
    const rows = await call(commands.runs());
    useRuns.setState({ loaded: true, error: undefined });
    useRuns.setPath("rows", keep(rows));
  } catch (e) {
    useRuns.setPath("error", message(e));
  }
}

/** Reads the runs, then again whenever a game quits or another seed is
 * installed, which change what a run's card says. A quit reads the
 * status too, so the buttons a running game held off come back at once
 * rather than at the next poll. Stopping undoes both. */
const started = once(async () => {
  const unlisten = await events.runsChanged.listen(() => {
    void load();
    void refresh();
  });
  const unsubscribe = useSeeds.subscribePath("history.installed.id", () => {
    void load();
  });
  await load();
  return () => {
    unlisten();
    unsubscribe();
  };
});

export const { init, stop } = started;

/** Makes a run on `target` and reads the list again. Throws why it
 * couldn't. */
export async function createRun(
  target: string,
  name: string,
  note: string,
  kind: RunKind,
): Promise<Playthrough> {
  const made = await call(commands.runCreate(target, name, note, kind));
  await load();
  return made;
}

/** Renames a run, sets its description and moves it to `target`. Throws why
 * it couldn't. */
export async function updateRun(
  id: string,
  name: string,
  note: string,
  target: string,
) {
  await call(commands.runUpdate(id, name, note, target, null));
  await load();
}

/** Makes an Archipelago run that hasn't started build from slot file
 * `file`: its settings come from the new file, so its draft is read again.
 * Throws why it couldn't, such as a file this version can't carry on. */
export async function replaceSlotFile(row: RunRow, file: string) {
  const { id, name, note, target } = row.run;
  await call(commands.runUpdate(id, name, note ?? "", target, file));
  forgetDraft(id);
  await load();
}

/** Deletes a run with its save. Leaves it first if it is the one open.
 * Throws why it couldn't. */
export async function deleteRun(id: string) {
  await call(commands.runDelete(id));
  if (useRoute.getState().run === id) {
    useRoute.setState({ tab: "Play", run: null });
  }
  forgetDraft(id);
  await load();
}

/** The runs to list, the most recently played first. Test runs, which the
 * CLI makes, list only with developer tools on. */
export function listed(rows: RunRow[], devTools: boolean): RunRow[] {
  const at = (r: RunRow) => r.run.played ?? r.run.created;
  return rows
    .filter((r) => devTools || !r.run.test)
    .sort((a, b) => at(b) - at(a));
}

/** The row of run `id` in `rows`, once read. */
export const rowIn = (rows: RunRow[], id: string | null) =>
  id === null ? undefined : rows.find((r) => r.run.id === id);

/** The row of run `id`, once read. */
export const useRunRow = (id: string | null) =>
  useRuns((s) => rowIn(s.rows, id));

/** The name a run gets when its name is left blank: `Playthrough N` for the
 * first N not taken, counting from how many runs there are. */
export function nextName(rows: RunRow[]): string {
  const taken = new Set(rows.map((r) => r.run.name));
  for (let n = rows.length + 1; ; n++) {
    if (!taken.has(`Playthrough ${n}`)) return `Playthrough ${n}`;
  }
}
