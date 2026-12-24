import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { commands, type DevLogic, events } from "@/bindings";
import { listening } from "@/features/window-frame";
import { call, keep, message } from "@/lib/api";

/** What dev mode's logic read last, and why the read itself failed. */
export interface DevLogicState {
  logic: DevLogic | null;
  failed?: string;
}

/** {@link DevLogicState}, and a way to read the files again now. */
export interface DevLogicRead extends DevLogicState {
  reload: () => void;
}

/** How many readers this window has. */
let readers = 0;

/** Has the app look at the files on disk while this window has a reader,
 * until the returned stop. */
function watching() {
  if (readers++ === 0) void commands.devLogicWatch(true);
  return () => {
    if (--readers === 0) void commands.devLogicWatch(false);
  };
}

/** Dev mode's logic, from the checkout on disk: read while `on`, and again
 * when a file there changes, when the window gets focus back and on ⌘R
 * (Ctrl+R). An answer that comes in after the next read starts is dropped,
 * and one that says what the last did changes nothing. */
export function useDevLogic(on: boolean): DevLogicRead {
  const asks = useRef(0);

  const [state, setState] = useState<DevLogicState>({ logic: null });

  const again = useCallback(() => {
    const ask = ++asks.current;
    const take = (next: (s: DevLogicState) => DevLogicState) => {
      if (ask === asks.current) setState((s) => keep(next(s))(s));
    };
    Promise.resolve()
      .then(() => call(commands.devLogic()))
      .then(
        (logic) => take(() => ({ logic })),
        (e) => take((s) => ({ ...s, failed: message(e) })),
      );
  }, []);

  useEffect(() => {
    if (!on) return;
    const key = (e: KeyboardEvent) => {
      if (!(e.metaKey || e.ctrlKey) || e.shiftKey || e.altKey) return;
      if (e.key.toLowerCase() !== "r") return;
      e.preventDefault();
      again();
    };
    const deaf = listening((cb) => events.devLogicChanged.listen(cb), again);
    const unwatch = watching();
    window.addEventListener("focus", again);
    window.addEventListener("keydown", key);
    again();
    return () => {
      asks.current++;
      deaf();
      unwatch();
      window.removeEventListener("focus", again);
      window.removeEventListener("keydown", key);
    };
  }, [on, again]);

  // Kept, because every part of the map takes this in as a memo dep: a new
  // object each render re-derives the whole map and rewrites the panel store
  // on every render of it.
  return useMemo(
    () => (on ? { ...state, reload: again } : { logic: null, reload: again }),
    [on, state, again],
  );
}
