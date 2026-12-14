import { createContext, type PointerEvent, use } from "react";
import { createStore, type StoreApi, useStore } from "zustand";
import type { LineProps } from "@/components/log-view/line";

/** A line a log can pick: anything with an id. */
interface Line {
  id: number;
}

/** The lines picked, by id, and the one a range starts from. */
interface Picked {
  ids: Set<number>;
  anchor?: number;
}

const NONE: Picked = { ids: new Set(), anchor: undefined };

/** The ids of every line from `from` to `to` in `items`, either way round.
 * Just `to` when `from` is gone. */
export function between(items: Line[], from: number, to: number): Set<number> {
  const a = items.findIndex((i) => i.id === from);
  const b = items.findIndex((i) => i.id === to);
  if (a < 0 || b < 0) return new Set([to]);
  const [lo, hi] = a < b ? [a, b] : [b, a];
  return new Set(items.slice(lo, hi + 1).map((i) => i.id));
}

/** The next pick after a press on `id`: shift spans from the anchor, ⌘ or
 * Ctrl toggles, and a plain press picks it alone, or clears it when it was
 * the only one. */
export function pressed(
  p: Picked,
  id: number,
  items: Line[],
  keys: { shift: boolean; toggle: boolean },
): Picked {
  if (keys.shift && p.anchor !== undefined)
    return { ...p, ids: between(items, p.anchor, id) };
  if (keys.toggle) {
    const ids = new Set(p.ids);
    if (!ids.delete(id)) ids.add(id);
    return { ids, anchor: id };
  }
  if (p.ids.size === 1 && p.ids.has(id)) return NONE;
  return { ids: new Set([id]), anchor: id };
}

/** A log's lines and its selection: lines picked by click, shift-click,
 * ⌘-click or a drag. */
interface LogLines {
  /** The lines shown, as the log last drew them. */
  shown: Line[];
  /** The lines picked, by id. */
  ids: Set<number>;
  /** The line a range starts from. */
  anchor?: number;
  /** A press on line `id`. Presses on a row's buttons or fields pass. */
  press: (e: PointerEvent, id: number) => void;
  /** The pointer reaching line `id`, which a drag spans to. */
  enter: (id: number) => void;
  /** Ends a drag. */
  release: () => void;
  clear: () => void;
  /** Picks every line shown. */
  all: () => void;
}

/** A log's store: its lines and their selection. Each line reads only
 * whether it's picked, so a pick redraws only the lines it changes. */
export function createLog() {
  let dragging = false;
  return createStore<LogLines>()((set, get) => ({
    shown: [],
    ...NONE,
    press: (e, id) => {
      if (e.button !== 0 || (e.target as Element).closest("button, input"))
        return;
      const keys = { shift: e.shiftKey, toggle: e.metaKey || e.ctrlKey };
      dragging = !keys.shift && !keys.toggle;
      set((p) => pressed(p, id, p.shown, keys));
    },
    enter: (id) => {
      if (!dragging) return;
      set((p) =>
        p.anchor === undefined ? p : { ids: between(p.shown, p.anchor, id) },
      );
    },
    release: () => {
      dragging = false;
    },
    clear: () => set(NONE),
    all: () => {
      const { shown } = get();
      set({ ids: new Set(shown.map((i) => i.id)), anchor: shown[0]?.id });
    },
  }));
}

/** The store of the log around the caller. */
export const LogContext = createContext<StoreApi<LogLines> | null>(null);

/** The store of the log around the caller, for its actions and
 * `getState`. Reading it doesn't subscribe. */
export function useLogStore() {
  const store = use(LogContext);

  if (!store) throw new Error("useLogStore has to be used within <LogScope>");

  return store;
}

/** What `select` picks from the log around the caller, re-rendering only
 * when that changes. */
export const useLog = <T>(select: (s: LogLines) => T): T =>
  useStore(useLogStore(), select);

/** What line `id` carries: its fill and its pointer handlers. */
export function useLine(id: number): LineProps {
  const selected = useLog((s) => s.ids.has(id));
  const { press, enter } = useLogStore().getState();

  return {
    selected,
    pointer: {
      onPointerDown: (e) => press(e, id),
      onPointerEnter: () => enter(id),
    },
  };
}
