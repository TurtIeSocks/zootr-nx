import { useEffect } from "react";
import { roll } from "@/stores/bench";

/** Rolls a new seed on ⌘⇧R (Ctrl+Shift+R), anywhere in the window. ⌘R alone
 * reads the logic on disk again, as in dev mode. */
export function useBenchKeys() {
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (!(e.metaKey || e.ctrlKey) || !e.shiftKey || e.altKey) return;
      if (e.key.toLowerCase() !== "r") return;
      e.preventDefault();
      void roll();
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, []);
}
