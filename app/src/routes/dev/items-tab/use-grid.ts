import { useEffect } from "react";
import { commands, events, type Intent } from "@/bindings";
import { call, message } from "@/lib/api";
import { useDev } from "@/stores/dev";
import { init } from "@/stores/items";

/** Reads so far, so a read a later one overtook is dropped. */
let reads = 0;

/** Reads the grid as the game holds it now, or why it can't be. */
export async function readGrid(): Promise<void> {
  const mine = ++reads;
  try {
    const view = await call(commands.devItems());
    if (mine === reads) useDev.setPath("grid", { status: "ok", view });
  } catch (e) {
    if (mine === reads)
      useDev.setPath("grid", { status: "error", error: message(e) });
  }
}

/** Writes what a click on cell `at` changes to the game, and shows the
 * grid it leaves. A refusal throws, for the editor to show. */
export async function clickCell(at: number, intent: Intent): Promise<void> {
  const mine = ++reads;
  const view = await call(commands.devClick(at, intent));
  if (mine === reads) useDev.setPath("grid", { status: "ok", view });
}

/** Reads the grid while it shows: at once, on each map change, and each
 * time the tracker sees Link's items change in the game. Starts the items
 * store too, as the pop outs do: it says whether the tiles draw the dump's
 * icons, and builds them, which no other part of this window asks for. */
export function useGridReads() {
  const map = useDev((s) => s.game.state?.map);

  useEffect(() => {
    void init();
  }, []);

  useEffect(() => {
    if (!map) return;
    void readGrid();
    const unlisten = events.itemsEvent.listen(() => void readGrid());
    return () => {
      void unlisten.then((off) => off());
    };
  }, [map]);
}
