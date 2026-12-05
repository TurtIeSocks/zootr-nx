import { getCurrentWindow } from "@tauri-apps/api/window";
import { ChevronDown, ChevronRight, PanelTop, X } from "lucide-react";
import type { MouseEvent } from "react";
import { FLOAT_BAR } from "@/bindings";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { ModeItems } from "@/pop-out/mode-menu";
import { useUi } from "@/stores/ui";

/** Props for {@link FloatBar}. */
interface FloatBarProps {
  title: string;
  /** Docked, with no game window to dock to. */
  waiting: boolean;
}

/** Collapses the pop out to its bar, or opens it again. */
const toggle = () => useUi.setPath("pop.collapsed", (c) => !c);

/**
 * The bar on top of a floating or docked pop out, all there is of it while
 * collapsed: the title, collapse, the mode menu and close. A floating one
 * drags by it. A docked one sits where the game puts it, so dragging it
 * floats it first.
 */
export function FloatBar({ title, waiting }: FloatBarProps) {
  const [mode] = useUi.usePath("pop.mode");
  const [collapsed] = useUi.usePath("pop.collapsed");
  const drags = mode === "floating" || undefined;

  const undock = (e: MouseEvent) => {
    if (mode !== "docked" || e.button !== 0 || e.detail > 1) return;
    if ((e.target as HTMLElement).closest("button")) return;
    useUi.setPath("pop.mode", "floating");
    void getCurrentWindow().startDragging();
  };

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: the bar drags and double-clicks like a title bar; its buttons do the same by keyboard.
    <div
      data-tauri-drag-region={drags}
      style={{ height: FLOAT_BAR }}
      className="flex shrink-0 select-none items-center gap-0.5 border-line border-b bg-surface px-1 text-ink text-xs"
      onDoubleClick={toggle}
      onMouseDown={undock}
    >
      <Button
        size="icon-xs"
        variant="ghost"
        aria-label={collapsed ? "Open" : "Collapse"}
        aria-expanded={!collapsed}
        onClick={toggle}
      >
        {collapsed ? <ChevronRight /> : <ChevronDown />}
      </Button>
      <span data-tauri-drag-region={drags} className="min-w-0 flex-1 truncate">
        {title}
        {waiting && (
          <span className="text-ink-faint"> · Waiting for the game</span>
        )}
      </span>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <Button size="icon-xs" variant="ghost" aria-label="Window mode">
            <PanelTop />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end" className="w-48">
          <ModeItems />
        </DropdownMenuContent>
      </DropdownMenu>
      <Button
        size="icon-xs"
        variant="ghost"
        aria-label="Close"
        onClick={() => void getCurrentWindow().close()}
      >
        <X />
      </Button>
    </div>
  );
}
