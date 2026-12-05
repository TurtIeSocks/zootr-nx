import { getCurrentWindow, PhysicalPosition } from "@tauri-apps/api/window";
import { useEffect, useRef, useState } from "react";
import { commands, events, type Frame } from "@/bindings";
import { message } from "@/lib/api";
import { hasBar, shows, takesClicks } from "@/pop-out/overlay";
import { saveUi, useUi } from "@/stores/ui";

/** Whether this pop out is collapsed to its bar: only a floating or docked
 * one has a bar to collapse to. */
export const isCollapsed = () => {
  const { mode, collapsed } = useUi.getState().pop;
  return hasBar(mode) && collapsed;
};

/** How long the game's window must hold still before an overlay with no
 * spot takes one on it. */
export const SETTLES_MS = 500;

/** The game places these: docked beside it, an overlay on it. */
const onGame = (mode: string) => mode === "docked" || mode === "overlay";

/**
 * Keeps this pop out's frame: puts it back where it last sat, in the mode
 * it had, then shows it (it opens hidden, so it never lands somewhere and
 * jumps); saves where it moves, and its size as it's resized while open;
 * and gives it its mode, side and collapse again whenever they change,
 * opening it again when the mode needs another kind of window. A
 * window that `fits` what it draws (the items, a section) sizes itself, so
 * its size isn't saved here.
 *
 * An overlay sits on its part of the game, which the page keeps: where it
 * was first put, then wherever it's dragged or resized while arranging.
 *
 * Returns where the game's window is while docked or an overlay, null
 * while there's no game.
 */
export function useWindowFrame(fits: boolean): Frame | null {
  const [mode] = useUi.usePath("pop.mode");
  const [side] = useUi.usePath("pop.side");
  const [collapsed] = useUi.usePath("pop.collapsed");
  const [show] = useUi.usePath("pop.show");
  const [clicks] = useUi.usePath("pop.clicks");
  const [game, setGame] = useState<Frame | null>(null);
  const shown = useRef(false);

  useEffect(() => {
    const win = getCurrentWindow();
    const first = !shown.current;
    shown.current = true;
    const at = useUi.getPath("windowAt");
    const size = useUi.getPath("windowSize");
    let live = true;
    let reopens = false;
    const placed =
      first && at && !onGame(mode)
        ? win.setPosition(new PhysicalPosition(at.x, at.y))
        : Promise.resolve();
    void placed
      .catch(() => undefined)
      .then(() =>
        commands.popOutShape({
          mode,
          side,
          collapsed: hasBar(mode) && collapsed,
          size: size && [size.width, size.height],
          overlay: {
            on: useUi.getPath("pop.on"),
            show: shows(show),
            clicks: takesClicks(clicks),
            fits,
          },
        }),
      )
      .then(async (r) => {
        if (r.status === "error")
          console.error(`Couldn't shape the window: ${r.error}`);
        else if (r.data.reopen) {
          // The mode needs another kind of window, built from what's saved.
          await saveUi();
          const done = await commands.popOutReopen();
          if (done.status === "error") throw new Error(done.error);
          reopens = true;
        } else if (live) {
          setGame(r.data.game);
          if (r.data.on) useUi.setPath("pop.on", r.data.on);
        }
      })
      .catch((e) => console.error(`Couldn't shape the window: ${message(e)}`))
      // It shows whatever the shaping did or didn't do, so it's never a
      // window you can't see, unless another takes its place.
      .finally(() => {
        if (first && !reopens) void win.show();
      });
    return () => {
      live = false;
    };
  }, [mode, side, collapsed, show, clicks, fits]);

  useEffect(() => {
    if (!onGame(mode)) return;
    let live = true;
    let stop = () => {};
    let settling: ReturnType<typeof setTimeout> | undefined;
    void events.gameFrame
      .listen((e) => {
        if (!live) return;
        setGame(e.payload);
        // Made an overlay before the game was seen, it takes its spot from
        // where it sits once the game's window holds still: it slides in
        // when the game's fullscreen desktop comes up.
        clearTimeout(settling);
        if (mode === "overlay" && e.payload && !useUi.getPath("pop.on"))
          settling = setTimeout(async () => {
            const on = await commands.overlaySpot();
            if (live && on) useUi.setPath("pop.on", on);
          }, SETTLES_MS);
      })
      .then((un) => {
        if (live) stop = un;
        else un();
      });
    return () => {
      live = false;
      clearTimeout(settling);
      stop();
    };
  }, [mode]);

  useEffect(() => {
    const win = getCurrentWindow();
    let live = true;
    const stops: (() => void)[] = [];
    const keep = (un: () => void) => {
      if (live) stops.push(un);
      else un();
    };
    // An overlay keeps a spot on the game while it's arranged, which the
    // app says only then.
    const arranged = async () => {
      const r = await commands.overlaySpot();
      if (live && r) useUi.setPath("pop.on", r);
    };
    // A docked window's spot is the game's to give, not its own.
    void win
      .onMoved(async () => {
        const mode = useUi.getPath("pop.mode");
        if (mode === "overlay") return arranged();
        if (mode === "docked") return;
        const { x, y } = await win.outerPosition();
        if (live) useUi.setPath("windowAt", { x, y });
      })
      .then(keep);
    if (!fits) {
      void win
        .onResized(async () => {
          if (useUi.getPath("pop.mode") === "overlay") return arranged();
          if (isCollapsed()) return;
          const { width, height } = await win.outerSize();
          if (live && !isCollapsed())
            useUi.setPath("windowSize", { width, height });
        })
        .then(keep);
    }
    return () => {
      live = false;
      for (const stop of stops) stop();
    };
  }, [fits]);

  return onGame(mode) ? game : null;
}
