import { useCallback, useEffect, useMemo, useState } from "react";
import { commands, type DevLogic } from "@/bindings";
import { call, message } from "@/lib/api";

/** What dev mode's logic read last, and why the read itself failed. */
export interface DevLogicState {
  logic: DevLogic | null;
  failed?: string;
}

/** {@link DevLogicState}, and a way to read the files again now. */
export interface DevLogicRead extends DevLogicState {
  reload: () => void;
}

/** Dev mode's logic, from the checkout on disk: read while `on`, and again
 * when the window gets focus back (after a save in the editor) and on ⌘R
 * (Ctrl+R). An answer that comes in after the next read starts is
 * dropped. */
export function useDevLogic(on: boolean): DevLogicRead {
  const [state, setState] = useState<DevLogicState>({ logic: null });
  const [asked, setAsked] = useState(0);

  const again = useCallback(() => setAsked((n) => n + 1), []);

  // biome-ignore lint/correctness/useExhaustiveDependencies: each ask reads again
  useEffect(() => {
    if (!on) return;
    let live = true;
    Promise.resolve()
      .then(() => call(commands.devLogic()))
      .then(
        (logic) => live && setState({ logic }),
        (e) => live && setState((s) => ({ ...s, failed: message(e) })),
      );
    return () => {
      live = false;
    };
  }, [on, asked]);
  useEffect(() => {
    if (!on) return;
    const key = (e: KeyboardEvent) => {
      if (!(e.metaKey || e.ctrlKey) || e.shiftKey || e.altKey) return;
      if (e.key.toLowerCase() !== "r") return;
      e.preventDefault();
      again();
    };
    window.addEventListener("focus", again);
    window.addEventListener("keydown", key);
    return () => {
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
