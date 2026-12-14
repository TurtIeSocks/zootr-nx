import {
  type FocusEvent,
  type MouseEvent,
  type PointerEvent,
  type ReactNode,
  useEffect,
  useRef,
} from "react";
import { commands } from "@/bindings";
import { FloatBar } from "@/features/window-frame/float-bar";
import { openModeMenu } from "@/features/window-frame/mode-menu";
import {
  backdrop,
  hasBar,
  useArranging,
  useBar,
  useHovered,
} from "@/features/window-frame/overlay";
import { typing } from "@/features/window-frame/pad";
import { ResizeEdges } from "@/features/window-frame/resize-edges";
import { useWindowFrame } from "@/features/window-frame/use-window-frame";
import { cn } from "@/lib/utils";
import { useUi } from "@/stores/ui";

/** Props for {@link PopOut}. */
interface PopOutProps {
  /** What the bar calls it. */
  title: string;
  /** The window sizes itself to what it draws, so its size isn't kept. */
  fits?: boolean;
  children: ReactNode;
}

/**
 * Every pop out's frame: back where it sat, in its mode, with the bar on
 * top while it floats or docks, and the mode menu on a right-click
 * anywhere in it. Collapsed, the page stays (and keeps its state) but only
 * the bar shows. An overlay shows its bar only while the overlays are
 * arranged. Every mode wears its look: a background (the theme's, none,
 * or a color to key out), an opacity and a scale. A floating one's window
 * is see-through, so the page paints its own background. A floating one
 * takes the key window only while a field
 * in it has focus, and gives it back to the game after: the game reads the
 * controller only while its window is key.
 */
export function PopOut({ title, fits = false, children }: PopOutProps) {
  const mode = useUi((s) => s.pop.mode);
  const look = useUi((s) => s.pop.look);

  useWindowFrame(fits);
  const hovered = useHovered();
  const typingNow = useRef(false);

  const floats = mode !== "window";
  const say = (now: boolean) => {
    if (!floats || typingNow.current === now) return;
    typingNow.current = now;
    void commands.popOutTyping(now);
  };
  // A press on a field asks for key before the field takes focus, since a
  // panel without key gets no typing.
  const press = (e: PointerEvent | FocusEvent) => {
    if (typing(e.target as Element)) say(true);
  };
  // Once focus has landed wherever it's going.
  const leave = () =>
    setTimeout(() => {
      if (!typing(document.activeElement)) say(false);
    });
  const openMenu = (e: MouseEvent) => {
    e.preventDefault();
    void openModeMenu();
  };

  // The window's own background shows only where the page has none.
  useEffect(() => {
    const clear = floats ? "transparent" : "";
    document.documentElement.style.backgroundColor = clear;
    document.body.style.backgroundColor = clear;
  }, [floats]);

  // Key gone to the game (a click on it) ends the typing, field or not.
  // biome-ignore lint/correctness/useExhaustiveDependencies: `say` reads the latest mode through `floats` on each render; the listener only needs swapping when that changes.
  useEffect(() => {
    const gone = () => say(false);
    window.addEventListener("blur", gone);
    return () => window.removeEventListener("blur", gone);
  }, [floats]);

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: the right-click menu is a shortcut; the bar's mode button and the dev header's reach it by keyboard.
    <div
      className={cn(
        "relative flex h-screen flex-col",
        look.background === "theme" && "bg-background",
      )}
      style={{ ...backdrop(look), opacity: look.opacity }}
      data-controls={look.controls}
      data-hover={hovered ?? undefined}
      onContextMenu={openMenu}
      onPointerDown={press}
      onFocus={press}
      onBlur={leave}
    >
      <Bar title={title} />
      <Edges />
      <Page>{children}</Page>
    </div>
  );
}

/** The page, scaled by the look. Collapsed, it stays (and keeps its
 * state) but is hidden. Subscribes to whether it is collapsed to the bar
 * and to the scale. */
function Page({ children }: { children: ReactNode }) {
  const hidden = useUi((s) => hasBar(s.pop.mode) && s.pop.collapsed);
  const scale = useUi((s) => s.pop.look.scale);

  return (
    <div
      className={hidden ? "hidden" : "min-h-0 flex-1"}
      style={scale === 1 ? undefined : { zoom: scale }}
    >
      {children}
    </div>
  );
}

/** The bar on top, while the mode has one. Subscribes to whether it shows. */
function Bar({ title }: { title: string }) {
  const bar = useBar();

  if (!bar) return null;

  return <FloatBar title={title} />;
}

/** The resize edges, while the overlays are arranged. Subscribes to
 * whether they are. */
function Edges() {
  const arranging = useArranging();

  if (!arranging) return null;

  return <ResizeEdges />;
}
