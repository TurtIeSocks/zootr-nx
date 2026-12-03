import {
  getCurrentWindow,
  PhysicalPosition,
  PhysicalSize,
} from "@tauri-apps/api/window";
import { useEffect, useRef } from "react";
import type { Section } from "@/bindings";
import { frameFor } from "@/items/fit-window";
import { GridSection } from "@/items/items-grid";
import { TITLES } from "@/items/layout";
import { init, useItems } from "@/stores/items";
import { useUi } from "@/stores/ui";

/** Props for {@link SectionWindow}. */
interface SectionWindowProps {
  section: Section;
}

/** One tracker section on a window of its own, for spreading the grid over
 * the screen. It draws the same tiles as the grid, on the shared background,
 * and comes back where it last sat. */
export function SectionWindow({ section }: SectionWindowProps) {
  const [ready] = useItems.usePath("loaded");
  const [background] = useItems.usePath("options.background");
  const [sections] = useItems.usePath("options.sections");
  const box = useRef<HTMLDivElement>(null);

  useEffect(() => {
    void init();
  }, []);

  useEffect(() => {
    if (ready) document.body.style.background = background;
  }, [ready, background]);

  // The window was made invisible, so it goes back to the spot and size it
  // last had before it shows: otherwise it appears at the tracker's spot and
  // jumps. It shows whatever the move did or didn't do, so it's never a
  // window you can't see.
  useEffect(() => {
    const win = getCurrentWindow();
    void win.setTitle(TITLES[section]);
    const at = useUi.getPath("windowAt");
    const size = useUi.getPath("windowSize");
    if (size) void win.setSize(new PhysicalSize(size.width, size.height));
    const sat = at
      ? win.setPosition(new PhysicalPosition(at.x, at.y))
      : Promise.resolve();
    void sat.catch(() => undefined).then(() => win.show());
    let live = true;
    let stop = () => {};
    void win
      .onMoved(() => {
        void win.outerPosition().then(({ x, y }) => {
          if (live) useUi.setPath("windowAt", { x, y });
        });
      })
      .then((un) => {
        if (live) stop = un;
      });
    return () => {
      live = false;
      stop();
    };
  }, [section]);

  // The window is as big as its tiles, unless it was made bigger than them:
  // then that size stands, until the tiles outgrow it.
  useEffect(() => {
    const el = box.current;
    if (!ready || !el) return;
    const win = getCurrentWindow();
    const fit = async () => {
      const need = await frameFor(el);
      const kept = useUi.getPath("windowSize");
      if (kept && kept.width >= need.width && kept.height >= need.height)
        return;
      void win.setSize(need);
    };
    const watch = new ResizeObserver(() => void fit());
    watch.observe(el);
    let live = true;
    let stop = () => {};
    void win
      .onResized(async () => {
        const outer = await win.outerSize();
        const need = await frameFor(el);
        if (outer.width > need.width + 2 || outer.height > need.height + 2) {
          useUi.setPath("windowSize", {
            width: outer.width,
            height: outer.height,
          });
        } else if (outer.width < need.width || outer.height < need.height) {
          // Made smaller than its tiles is the way back to snug: it forgets
          // the size, so the next fit lands on the tiles alone.
          useUi.setPath("windowSize", null);
          void fit();
        }
      })
      .then((un) => {
        if (live) stop = un;
      });
    return () => {
      live = false;
      stop();
      watch.disconnect();
    };
  }, [ready]);

  // A section hidden from the grid still has its placement, so a piece keeps
  // its tiles once the grid stops showing them.
  const placement = sections.find((p) => p.section === section);
  if (!ready || !placement) return null;
  return (
    <div ref={box} className="inline-block p-3" style={{ background }}>
      <GridSection placement={placement} />
    </div>
  );
}
