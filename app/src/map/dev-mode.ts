import { useEffect } from "react";
import { useDevTools } from "@/stores/config";
import { useUi } from "@/stores/ui";

/** Whether the map is in dev mode: one switch for every map window, with
 * Developer Tools on. */
export function useMapDev() {
  const [on] = useUi.usePath("mapDev");
  return useDevTools() && on;
}

/** Turns map dev mode on or off, in every map window. */
export const toggleMapDev = () => useUi.setPath("mapDev", (on) => !on);

/** Toggles map dev mode on ⌘⇧D (Ctrl+Shift+D), anywhere in the window,
 * while `enabled`. */
export function useMapDevKey(enabled: boolean) {
  useEffect(() => {
    if (!enabled) return;
    const key = (e: KeyboardEvent) => {
      if (!(e.metaKey || e.ctrlKey) || !e.shiftKey) return;
      if (e.key.toLowerCase() !== "d") return;
      e.preventDefault();
      toggleMapDev();
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [enabled]);
}
