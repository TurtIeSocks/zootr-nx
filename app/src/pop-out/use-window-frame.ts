import { getCurrentWindow, PhysicalPosition } from "@tauri-apps/api/window";
import { useEffect, useRef, useState } from "react";
import { commands, events, type Frame } from "@/bindings";
import { message } from "@/lib/api";
import { saveUi, useUi } from "@/stores/ui";

/** Whether this pop out is collapsed to its bar: only a floating or docked
 * one has a bar to collapse to. */
export const isCollapsed = () => {
  const { mode, collapsed } = useUi.getState().pop;
  return mode !== "window" && collapsed;
};

/**
 * Keeps this pop out's frame: puts it back where it last sat, in the mode
 * it had, then shows it (it opens hidden, so it never lands somewhere and
 * jumps); saves where it moves, and its size as it's resized while open;
 * and gives it its mode, side and collapse again whenever they change,
 * opening it again when the mode needs another kind of window. A
 * window that `fits` what it draws (the items, a section) sizes itself, so
 * its size isn't saved here.
 *
 * Returns where the game's window is while docked, null while there's no
 * game to dock to.
 */
export function useWindowFrame(fits: boolean): Frame | null {
  const [mode] = useUi.usePath("pop.mode");
  const [side] = useUi.usePath("pop.side");
  const [collapsed] = useUi.usePath("pop.collapsed");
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
      first && at && mode !== "docked"
        ? win.setPosition(new PhysicalPosition(at.x, at.y))
        : Promise.resolve();
    void placed
      .catch(() => undefined)
      .then(() =>
        commands.popOutShape({
          mode,
          side,
          collapsed: mode !== "window" && collapsed,
          size: size && [size.width, size.height],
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
        } else if (live) setGame(r.data.game);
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
  }, [mode, side, collapsed]);

  useEffect(() => {
    if (mode !== "docked") return;
    let live = true;
    let stop = () => {};
    void events.gameFrame
      .listen((e) => {
        if (live) setGame(e.payload);
      })
      .then((un) => {
        if (live) stop = un;
        else un();
      });
    return () => {
      live = false;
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
    // A docked window's spot is the game's to give, not its own.
    void win
      .onMoved(async () => {
        if (useUi.getPath("pop.mode") === "docked") return;
        const { x, y } = await win.outerPosition();
        if (live) useUi.setPath("windowAt", { x, y });
      })
      .then(keep);
    if (!fits) {
      void win
        .onResized(async () => {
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

  return mode === "docked" ? game : null;
}
