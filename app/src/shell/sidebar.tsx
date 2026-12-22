import { type Block, SIDEBAR } from "@/lib/nav";
import { MAC } from "@/lib/platform";
import { cn } from "@/lib/utils";
import { AppMenu } from "@/shell/app-menu";
import { BlockItems } from "@/shell/block-items";
import { BootHeader } from "@/shell/boot-header";
import { useMode } from "@/shell/hooks";
import { RunHeader } from "@/shell/run-header";
import { SidebarFoot } from "@/shell/sidebar-foot";

/** The app's only navigation, running the window's full height. It reads
 * nothing: the nav reads the mode. */
export function Sidebar() {
  return (
    <aside className="flex min-h-0 flex-col border-line border-r bg-sidebar">
      <div
        data-tauri-drag-region
        className={cn(
          "flex h-(--titlebar) shrink-0 items-center px-3",
          // Clear of the macOS window buttons; in line with the nav elsewhere.
          MAC && "justify-end",
        )}
      >
        <AppMenu />
      </div>
      <SidebarNav />
      <SidebarFoot />
    </aside>
  );
}

/** A block's key: its title, or its first entry. */
const blockKey = (b: Block) => b.title ?? JSON.stringify(b.entries[0]);

/** The nav: the header of the run or agent's run open, then the blocks of the mode. It
 * reads the mode, so opening or closing a run draws it alone. */
function SidebarNav() {
  const mode = useMode();

  return (
    <nav
      aria-label="Sidebar"
      className="min-h-0 flex-1 overflow-auto px-2 pt-1 pb-3"
    >
      {mode === "boot" ? (
        <BootHeader />
      ) : mode === "outside" ? null : (
        <RunHeader />
      )}
      {SIDEBAR[mode].map((block) => (
        <BlockItems key={blockKey(block)} block={block} />
      ))}
    </nav>
  );
}
