import { useShell } from "@/stores/shell";

/** The next piece of work's id. */
let next = 0;

/** Runs `run`, and has the map say `what` for as long as it takes: the
 * backend works on after the tool that asked is put away. */
export async function atWork<T>(what: string, run: () => Promise<T>) {
  const mine = { id: next++, what, since: Date.now() };
  useShell.setPath("pages", (pages) => ({
    ...pages,
    working: [...(pages?.working ?? []), mine],
  }));
  try {
    return await run();
  } finally {
    useShell.setPath("pages", (pages) => ({
      ...pages,
      working: pages?.working?.filter((w) => w.id !== mine.id),
    }));
  }
}
