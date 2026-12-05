import {
  type FocusEvent,
  type MouseEvent,
  type PointerEvent,
  type ReactNode,
  useEffect,
  useRef,
  useState,
} from "react";
import { commands } from "@/bindings";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { FloatBar } from "@/pop-out/float-bar";
import { ModeItems } from "@/pop-out/mode-menu";
import { useWindowFrame } from "@/pop-out/use-window-frame";
import { useUi } from "@/stores/ui";

/** Input types that take typing; the rest (a checkbox, a slider) don't. */
const TEXT = new Set([
  "",
  "text",
  "search",
  "number",
  "email",
  "url",
  "password",
  "tel",
]);

/** Whether `el` is somewhere to type. */
function typing(el: Element | null): boolean {
  if (el instanceof HTMLTextAreaElement) return true;
  if (el instanceof HTMLInputElement) return TEXT.has(el.type);
  return el instanceof HTMLElement && el.isContentEditable;
}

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
 * the bar shows. A floating one takes the key window only while a field
 * in it has focus, and gives it back to the game after: the game reads the
 * controller only while its window is key.
 */
export function PopOut({ title, fits = false, children }: PopOutProps) {
  const game = useWindowFrame(fits);
  const [mode] = useUi.usePath("pop.mode");
  const [collapsed] = useUi.usePath("pop.collapsed");
  const [menuAt, setMenuAt] = useState<{ x: number; y: number } | null>(null);
  const floats = mode !== "window";

  const typingNow = useRef(false);
  const say = (now: boolean) => {
    if (!floats || typingNow.current === now) return;
    typingNow.current = now;
    void commands.popOutTyping(now);
  };
  // Key gone to the game (a click on it) ends the typing, field or not.
  // biome-ignore lint/correctness/useExhaustiveDependencies: `say` reads the latest mode through `floats` on each render; the listener only needs swapping when that changes.
  useEffect(() => {
    const gone = () => say(false);
    window.addEventListener("blur", gone);
    return () => window.removeEventListener("blur", gone);
  }, [floats]);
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
    setMenuAt({ x: e.clientX, y: e.clientY });
  };

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: the right-click menu is a shortcut; the bar's mode button and the dev header's reach it by keyboard.
    <div
      className="flex h-screen flex-col"
      onContextMenu={openMenu}
      onPointerDown={press}
      onFocus={press}
      onBlur={leave}
    >
      {floats && (
        <FloatBar title={title} waiting={mode === "docked" && !game} />
      )}
      <div className={floats && collapsed ? "hidden" : "min-h-0 flex-1"}>
        {children}
      </div>
      <DropdownMenu
        open={!!menuAt}
        onOpenChange={(open) => !open && setMenuAt(null)}
      >
        <DropdownMenuTrigger asChild>
          <span
            aria-hidden
            className="pointer-events-none fixed size-0"
            style={{ left: menuAt?.x ?? 0, top: menuAt?.y ?? 0 }}
          />
        </DropdownMenuTrigger>
        <DropdownMenuContent align="start" className="w-48">
          <ModeItems />
        </DropdownMenuContent>
      </DropdownMenu>
    </div>
  );
}
