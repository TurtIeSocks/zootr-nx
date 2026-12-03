import { useEffect } from "react";
import { useDevTools } from "@/stores/config";
import { useUi } from "@/stores/ui";

/** Whether the map is in dev mode: kept on in this window, with Developer
 * Tools on. */
export function useMapDev() {
  const [on] = useUi.usePath("mapDev");
  return useDevTools() && on;
}

/** Turns this window's map dev mode on or off. */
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
