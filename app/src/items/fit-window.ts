import { getCurrentWindow, PhysicalSize } from "@tauri-apps/api/window";

/** The frame size that gives `el` room. `setSize` sizes the frame, and the
 * window's own bar comes out of the content, so the bar goes back on top.
 * Both window sizes the API offers report the frame, so the bar is measured
 * instead: whatever the frame has that the page doesn't. */
export async function frameFor(el: HTMLElement) {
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
    Math.ceil(height * scale) + bar.height,
  );
}
