import { useEffect } from "react";
import { typing } from "@/lib/typing";

/** Escape puts a tool of the map's away while its hint is up. It's taken
 * before a check's or a room's card sees it, which would close too. `close`
 * is module level, so the key stays bound. */
export function usePutAway(close: () => void) {
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || typing(e)) return;
      e.stopPropagation();
      close();
    };
    window.addEventListener("keydown", key, true);
    return () => window.removeEventListener("keydown", key, true);
  }, [close]);
}
