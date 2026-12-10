import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useRef } from "react";
import { frameFor } from "@/items/fit-window";
import { ItemsGrid } from "@/items/items-grid";
import { useWindowBackground } from "@/items/window-background";
import { init, useItems } from "@/stores/items";

/** The pop out: the grid alone on its background, for OBS to capture. The
 * window follows the grid's size. */
export function TrackerWindow() {
  const [ready] = useItems.usePath("loaded");
  const onBody = useWindowBackground();
  const grid = useRef<HTMLDivElement>(null);

  useEffect(() => {
    void init();
  }, []);

  useEffect(() => {
    const el = grid.current;
    if (!ready || !el) return;
    // The last size asked for. A window that came back smaller than that
    // won't grow on being asked again, and asking on every re-measure is a
    // resize event per beat with nothing to show for it.
    let asked: { width: number; height: number } | undefined;
    const fit = new ResizeObserver(() => {
      void frameFor(el).then((size) => {
        if (!size) return;
        if (asked && asked.width === size.width && asked.height === size.height)
          return;
        asked = { width: size.width, height: size.height };
        void getCurrentWindow().setSize(size);
      });
    });
    fit.observe(el);
    return () => fit.disconnect();
  }, [ready]);

  if (!ready) return null;
  return (
    <div ref={grid} className="inline-block">
      <ItemsGrid bare={onBody} />
    </div>
  );
}
