import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useRef } from "react";
import type { Section } from "@/bindings";
import { GridSection } from "@/features/tracker";
import { TITLES } from "@/lib/items/layout";
import { frameFor } from "@/routes/pop-out/shared/fit-window";
import { useWindowBackground } from "@/routes/pop-out/shared/window-background";
import { init, useItems } from "@/stores/items";
import { useUi } from "@/stores/ui";

/** Props for {@link SectionWindow}. */
interface SectionWindowProps {
  section: Section;
}

/** One tracker section on a window of its own, for spreading the grid over
 * the screen. It draws the same tiles as the grid, on the shared background,
 * sized to them. */
export function SectionWindow({ section }: SectionWindowProps) {
  const ready = useItems((s) => s.loaded);
  const background = useItems((s) => s.options.background);

  const onBody = useWindowBackground();

  const sections = useItems((s) => s.options.sections);

  const box = useRef<HTMLDivElement>(null);

  useEffect(() => {
    void init();
  }, []);

  // The pop out's frame puts it back where it sat and shows it.
  useEffect(() => {
    void getCurrentWindow().setTitle(TITLES[section]);
  }, [section]);

  // The window is as big as its tiles, unless it was made bigger than them:
  // then that size stands, until the tiles outgrow it.
  useEffect(() => {
    const el = box.current;
    if (!ready || !el) return;
    const win = getCurrentWindow();
    const fit = async () => {
      const need = await frameFor(el);
      if (!need) return;
      const kept = useUi.getPath("windowSize");
      if (kept && kept.width >= need.width && kept.height >= need.height)
        return;
      void win.setSize(need);
    };
    let live = true;
    let stop = () => {};
    // What the window last measured as, so a resize can be told apart from
    // the resize this piece asked for. Only a window that really got smaller
    // is a drag: the size our own fit came back down to is the window's
    // limit, and asking for the size it just refused is the loop that holds
    // a core, one `setSize` and one `ui.json` write at a time.
    let last: { width: number; height: number } | undefined;
    void win.outerSize().then((at) => {
      if (live) last = at;
    });
    // biome-ignore lint/suspicious/noFocusedTests: does not apply
    const watch = new ResizeObserver(() => void fit());
    watch.observe(el);
    void win
      .onResized(async () => {
        const outer = await win.outerSize();
        const need = await frameFor(el);
        if (!need || !live) return;
        const shrank =
          last !== undefined &&
          (outer.width < last.width || outer.height < last.height);
        last = outer;
        if (outer.width > need.width + 2 || outer.height > need.height + 2) {
          useUi.setPath("windowSize", {
            width: outer.width,
            height: outer.height,
          });
        } else if (outer.width < need.width || outer.height < need.height) {
          if (!shrank) return;
          // Made smaller than its tiles is the way back to snug: it forgets
          // the size, so the next fit lands on the tiles alone.
          useUi.setPath("windowSize", null);
          // biome-ignore lint/suspicious/noFocusedTests: does not apply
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
    <div
      ref={box}
      className="inline-block p-3"
      style={onBody ? undefined : { background }}
    >
      <GridSection placement={placement} />
    </div>
  );
}
