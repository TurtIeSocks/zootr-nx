import { type MouseEvent, type ReactNode, useState } from "react";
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
 * the bar shows. A floating one gives the game back its key window after
 * any click that doesn't land somewhere to type: the game reads the
 * controller only while its window is key.
 */
export function PopOut({ title, fits = false, children }: PopOutProps) {
  const game = useWindowFrame(fits);
  const [mode] = useUi.usePath("pop.mode");
  const [collapsed] = useUi.usePath("pop.collapsed");
  const [menuAt, setMenuAt] = useState<{ x: number; y: number } | null>(null);
  const floats = mode !== "window";

  // After the click, once focus has landed where it's going.
  const release = () =>
    setTimeout(() => {
      if (floats && !typing(document.activeElement))
        void commands.popOutRelease();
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
      onPointerUp={release}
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
