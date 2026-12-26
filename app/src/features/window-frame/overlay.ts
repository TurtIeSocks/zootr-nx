import { getCurrentWindow } from "@tauri-apps/api/window";
import { type CSSProperties, useEffect, useState } from "react";
import {
  commands,
  events,
  type Hovered,
  type PopMode,
  type Show,
} from "@/bindings";
import { sectionOf } from "@/lib/items/layout";
import { type Look, MINIMAP, useUi } from "@/stores/ui";

/** The modes with a bar on top, which collapse to it. */
export const hasBar = (mode: PopMode) =>
  mode === "floating" || mode === "docked";

/** Whether this pop out shows a map, whose Look can fade its controls. */
export const showsMap = () =>
  ["map", MINIMAP].includes(getCurrentWindow().label);

/** Trackers (the items, a section) are glanced at, so clicks go through
 * them to the game. */
const glanced = (label: string) =>
  label === "tracker" || sectionOf(label) !== null;

/** When this overlay shows: as picked, or the dev panel on a left stick
 * click and the rest always. */
export function shows(show: Show | null): Show {
  return show ?? (getCurrentWindow().label === "dev" ? "toggle" : "always");
}

/** Whether this overlay shows only in play: as picked, or the maps. */
export function onlyInPlay(inPlay: boolean | null): boolean {
  return inPlay ?? showsMap();
}

/** Whether this overlay takes clicks: as picked, or all but the trackers. */
export function takesClicks(clicks: boolean | null): boolean {
  return clicks ?? !glanced(getCurrentWindow().label);
}

/** The backgrounds a pop out can have, by what the menu calls them. A
 * streamer's capture keys out a chroma color. */
export const BACKGROUNDS: [string, string][] = [
  ["theme", "Theme"],
  ["transparent", "Transparent"],
  ["#00b140", "Chroma green"],
  ["#ff00ff", "Chroma magenta"],
  ["#000000", "Black"],
];

/** The style a look's background gives a pop out: none for the theme's.
 * Otherwise it paints the color itself, and the page's own backdrop
 * (`bg-backdrop-*`) gives way to it. */
export function backdrop(look: Look): CSSProperties | undefined {
  if (look.background === "theme") return undefined;
  return {
    background: look.background,
    "--backdrop": "transparent",
  } as CSSProperties;
}

/** Whether this pop out shows its bar: floating or docked, or an overlay
 * being arranged. The bar holds the mode button then, so the page's own
 * can hide. */
export function useBar(): boolean {
  const mode = useUi((s) => s.pop.mode);

  const arranging = useArranging();

  return hasBar(mode) || arranging;
}

/** Hands each payload `listen` hears to `on`, until the returned stop,
 * even one called before the listener is up. */
export function listening<T>(
  listen: (cb: (e: { payload: T }) => void) => Promise<() => void>,
  on: (payload: T) => void,
): () => void {
  let live = true;
  let stop = () => {};
  void listen((e) => {
    if (live) on(e.payload);
  }).then((un) => {
    if (live) stop = un;
    else un();
  });
  return () => {
    live = false;
    stop();
  };
}

/** Whether the overlays are being arranged, as the app says. */
export function useArranging(): boolean {
  const mode = useUi((s) => s.pop.mode);

  const [arranging, setArranging] = useState(false);

  useEffect(() => {
    if (mode !== "overlay") return;
    let live = true;
    void commands.overlayArranging().then((on) => {
      if (live) setArranging(on);
    });
    const stop = listening((cb) => events.arranging.listen(cb), setArranging);
    return () => {
      live = false;
      stop();
    };
  }, [mode]);

  return mode === "overlay" && arranging;
}

/** Whether the cursor moves on this overlay, as the app's watch says: a
 * panel the game keeps key from gets no mouse moves, so `:hover` sticks.
 * Null when it isn't an overlay, where `:hover` works. */
export function useHovered(): boolean | null {
  const mode = useUi((s) => s.pop.mode);

  const [hovered, setHovered] = useState(false);

  useEffect(() => {
    if (mode !== "overlay") return;
    const label = getCurrentWindow().label;
    return listening(
      (cb) => events.hovered.listen(cb),
      (h: Hovered) => {
        if (h.label === label) setHovered(h.on);
      },
    );
  }, [mode]);

  return mode === "overlay" ? hovered : null;
}
