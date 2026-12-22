import { useEffect } from "react";
import type { createLog } from "@/components/log-view/use-selection";
import { typing } from "@/lib/typing";

/** ⌘C copies the selection, ⌘A selects every line shown, Esc clears,
 * outside any field. */
export function useLogKeys(
  store: ReturnType<typeof createLog>,
  copy: () => void,
) {
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (typing(e)) return;
      const cmd = e.metaKey || e.ctrlKey;
      const { clear, all, ids } = store.getState();
      if (e.key === "Escape") clear();
      else if (cmd && e.key === "a") all();
      else if (cmd && e.key === "c" && ids.size > 0) copy();
      else return;
      e.preventDefault();
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  });
}
