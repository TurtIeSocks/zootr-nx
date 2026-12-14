import { getCurrentWindow } from "@tauri-apps/api/window";
import { ChevronDown, ChevronRight, PanelTop, X } from "lucide-react";
import type { MouseEvent } from "react";
import { FLOAT_BAR } from "@/bindings";
import { GhostIconButton } from "@/components/buttons/ghost";
import { openModeMenu } from "@/features/window-frame/mode-menu";
import { useGameFrame } from "@/stores/game-frame";
import { useUi } from "@/stores/ui";

/** Props for {@link FloatBar}. */
interface FloatBarProps {
  title: string;
}

/** Collapses the pop out to its bar, or opens it again. */
const toggle = () => useUi.setPath("pop.collapsed", (c) => !c);

/**
 * The bar on top of a floating or docked pop out, all there is of it while
 * collapsed: the title, collapse, the mode menu and close. A floating one
 * drags by it. A docked one sits where the game puts it, so dragging it
 * floats it first.
 */
export function FloatBar({ title }: FloatBarProps) {
  const mode = useUi((s) => s.pop.mode);

  // An overlay drags while it's arranged, the only time it has a bar.
  const drags = mode === "floating" || mode === "overlay" || undefined;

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
      onDoubleClick={mode === "overlay" ? undefined : toggle}
      onMouseDown={undock}
    >
      {mode !== "overlay" && <CollapseButton />}
      <span data-tauri-drag-region={drags} className="min-w-0 flex-1 truncate">
        {title}
        <WaitingNote />
      </span>
      <GhostIconButton
        aria-label="Window mode"
        onClick={() => void openModeMenu()}
      >
        <PanelTop />
      </GhostIconButton>
      <GhostIconButton
        aria-label="Close"
        onClick={() => void getCurrentWindow().close()}
      >
        <X />
      </GhostIconButton>
    </div>
  );
}

/** Opens the page again, or collapses it to the bar. Subscribes to
 * whether it is collapsed. */
function CollapseButton() {
  const collapsed = useUi((s) => s.pop.collapsed);

  return (
    <GhostIconButton
      aria-label={collapsed ? "Open" : "Collapse"}
      aria-expanded={!collapsed}
      onClick={toggle}
    >
      {collapsed ? <ChevronRight /> : <ChevronDown />}
    </GhostIconButton>
  );
}

/** Says the bar is docked with no game window to dock to. Subscribes to
 * whether it's docked and whether a game frame is known. */
function WaitingNote() {
  const docked = useUi((s) => s.pop.mode === "docked");
  const seen = useGameFrame((s) => s.frame !== null);

  if (!docked || seen) return null;

  return <span className="text-ink-faint"> · Waiting for the game</span>;
}
