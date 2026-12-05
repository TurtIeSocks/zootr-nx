import { getCurrentWindow, PhysicalSize } from "@tauri-apps/api/window";
import { FLOAT_BAR } from "@/bindings";
import { isCollapsed } from "@/pop-out/use-window-frame";
import { useUi } from "@/stores/ui";

/** The frame size that gives `el` room. `setSize` sizes the frame, and the
 * window's own bar comes out of the content, so the bar goes back on top.
 * Both window sizes the API offers report the frame, so the bar is measured
 * instead: whatever the frame has that the page doesn't. A floating window's
 * bar is the page's own, above `el`, so it goes on top too. Null while the
 * window is collapsed to that bar: then it has no tiles to fit. */
export async function frameFor(el: HTMLElement) {
  if (isCollapsed()) return null;
  const ours = useUi.getPath("pop.mode") === "window" ? 0 : FLOAT_BAR;
  const win = getCurrentWindow();
  const [scale, frame] = await Promise.all([
    win.scaleFactor(),
    win.outerSize(),
  ]);
  const { width, height } = el.getBoundingClientRect();
  const bar = {
    width: Math.max(0, frame.width - window.innerWidth * scale),
    height: Math.max(0, frame.height - window.innerHeight * scale),
  };
  return new PhysicalSize(
    Math.ceil(width * scale) + bar.width,
    Math.ceil((height + ours) * scale) + bar.height,
  );
}
