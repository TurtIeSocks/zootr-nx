import { Navigation } from "lucide-react";
import type { Area } from "@/bindings";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { usePanel } from "@/features/map-view/panel-store";
import { partsOf, shortcutsOf } from "@/features/map-view/parts";
import { PartsMenu } from "@/features/map-view/parts-menu";

/** Props for {@link RoomWarps}. */
interface RoomWarpsProps {
  /** The dungeon shown. */
  area: Area;
  age: 0 | 1;
}

/** Dev mode's list of a dungeon's rooms, over its map's corner, each with
 * its warp, then its shortcuts. */
export function RoomWarps({ area, age }: RoomWarpsProps) {
  const on = usePanel((s) => s.dev.on);
  const warping = usePanel((s) => s.dev.warping);
  const parts = usePanel((s) => s.dev.parts);
  const shortcuts = usePanel((s) => s.dev.shortcuts);

  if (!on || !warping || !parts) return null;

  const mine = partsOf(parts, area, age);
  const quick = shortcutsOf(shortcuts, area);

  if (mine.length === 0 && quick.length === 0) return null;

  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button
          size="icon-sm"
          variant="secondary"
          className="shadow-md"
          aria-label={`Warp to a room of ${area.label}`}
        >
          <Navigation />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent
        align="start"
        side="right"
        className="max-h-[70vh] overflow-auto"
      >
        <PartsMenu
          label={`${area.label} rooms`}
          parts={mine}
          shortcuts={quick}
        />
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
