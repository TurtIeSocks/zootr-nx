import { getCurrentWindow, PhysicalPosition } from "@tauri-apps/api/window";
import { useEffect, useRef } from "react";
import { commands, events } from "@/bindings";
import {
  hasBar,
  onlyInPlay,
  shows,
  takesClicks,
} from "@/features/window-frame/overlay";
import { message } from "@/lib/api";
import { useGameFrame } from "@/stores/game-frame";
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
 * jumps), unless it's an overlay, which shows with the game; saves where it moves, and its size as it's resized while open;
 * and gives it its mode, side and collapse again whenever they change,
 * opening it again when the mode needs another kind of window. A
 * window that `fits` what it draws (the items, a section) sizes itself, so
 * its size isn't saved here.
 *
 * An overlay sits on its part of the game, which the page keeps: where it
 * was first put, then wherever it's dragged or resized while arranging.
 *
 * Keeps where the game's window is, while docked or an overlay, in the
 * game frame store, where the bar's waiting note reads it. The frame goes
 * when the pop out does.
 */
export function useWindowFrame(fits: boolean) {
  const mode = useUi((s) => s.pop.mode);
  const side = useUi((s) => s.pop.side);
  const collapsed = useUi((s) => s.pop.collapsed);
  const show = useUi((s) => s.pop.show);
  const inPlay = useUi((s) => s.pop.inPlay);
  const clicks = useUi((s) => s.pop.clicks);

  const shown = useRef(false);

  useEffect(() => {
    const win = getCurrentWindow();
    const first = !shown.current;
    shown.current = true;
    const at = useUi.getPath("windowAt");
    const size = useUi.getPath("windowSize");
    let live = true;
    let staysHidden = false;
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
            in_play: onlyInPlay(inPlay),
            clicks: takesClicks(clicks),
            fits,
          },
        }),
      )
      .then(async (r) => {
        if (r.status === "error") throw new Error(r.error);
        if (r.data.reopen) {
          // The mode needs another kind of window, built from what's saved.
          await saveUi();
          const done = await commands.popOutReopen();
          if (done.status === "error") throw new Error(done.error);
          staysHidden = true;
          return;
        }
        // In game mode the page shows over the game without its window. The
        // watch shows an overlay's once the game's on screen: shown here, it
        // stayed up with no game, the watch having hidden it already, and
        // took the game's focus on Windows.
        staysHidden = r.data.staged || mode === "overlay";
        if (live) {
          useGameFrame.setPath("frame", r.data.game);
          if (r.data.on) useUi.setPath("pop.on", r.data.on);
        }
      })
      .catch((e) => console.error(`Couldn't shape the window: ${message(e)}`))
      // It shows whatever the shaping did or didn't do, so it's never a
      // window you can't see, unless it's an overlay.
      .finally(() => {
        if (first && !staysHidden) void win.show();
      });
    return () => {
      live = false;
    };
  }, [mode, side, collapsed, show, inPlay, clicks, fits]);

  useEffect(() => {
    if (!onGame(mode)) return;
    let live = true;
    let stop = () => {};
    let settling: ReturnType<typeof setTimeout> | undefined;
    void events.gameFrame
      .listen((e) => {
        if (!live) return;
        useGameFrame.setPath("frame", e.payload);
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

  useEffect(() => () => useGameFrame.setPath("frame", null), []);
}
