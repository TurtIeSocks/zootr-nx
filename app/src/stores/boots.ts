import { create } from "zustand";
import { dotPath } from "zustand-dot";
import { type BootRow, commands } from "@/bindings";
import { call, keep, message } from "@/lib/api";
import { once } from "@/stores/once";
import { useRoute } from "@/stores/route";

/** The games agents started on this machine, as the backend lists them. */
interface Boots {
  /** The list has been read once. */
  loaded: boolean;
  /** Newest first. */
  rows: BootRow[];
  /** Why the last read failed, until one works. */
  error?: string;
}

/** The boots store. {@link load} fills it. */
export const useBoots = create<Boots>()(
  dotPath((): Boots => ({ loaded: false, rows: [] })),
);

/** Reads the boots again. An unchanged list keeps its identity. */
export async function load() {
  try {
    const rows = await call(commands.boots());
    useBoots.setState({ loaded: true, error: undefined });
    useBoots.setPath("rows", keep(rows));
  } catch (e) {
    useBoots.setPath("error", message(e));
  }
}

/** Reads the boots at launch when the app opens inside one, whose name
 * and whether it's still there only the list says. Anywhere else, the
 * Agent runs page reads them. */
const started = once(async () => {
  if (useRoute.getState().boot !== null) await load();
  return () => {};
});

export const { init, stop } = started;

/** What boot `row` is called: its seed's name, else the kept save's it
 * continued, else a new file. One with no record goes by its folder. */
export function bootName({ id, played }: BootRow): string {
  if (!played) return id;
  return played.seed?.name || played.from || "New file";
}

/** The name of boot `id` in `rows`, once read. */
export const bootNameIn = (rows: BootRow[], id: string | null) => {
  const row = rows.find((r) => r.id === id);
  return row && bootName(row);
};
