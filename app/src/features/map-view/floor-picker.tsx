import { Segmented } from "@/components/ui/segmented";
import { GLASS } from "@/features/map-view/glass";
import type { PickerProps } from "@/features/map-view/picker-props";
import { useAllFloors } from "@/features/map-view/shown-levels";
import { useThree } from "@/features/map-view/use-three";
import { areaOf, isDungeon } from "@/lib/map/levels";
import { cn } from "@/lib/utils";
import { useShell } from "@/stores/shell";

/** The picker's word for every floor at once. */
const ALL = "All";

/** A dungeon's floors, the highest on top, as the game stacks them down
 * its map's left side. In 3D the one picked hides those over it, and All
 * hides none. Nothing for one floor, or outside a dungeon. */
export function FloorPicker({ state, level, onLevel }: PickerProps) {
  const all = useAllFloors();
  const three = useThree();

  const area = areaOf(state, level);
  const floors =
    area && isDungeon(area) ? (state.floors[area.pictures[0]] ?? []) : [];

  if (floors.length < 2) return null;

  const labels = [...floors].reverse().map((f) => f.label);
  const pick = (floor: string) => {
    if (three) useShell.setPath("pages.allFloors", floor === ALL);
    if (floor !== ALL) onLevel({ ...level, floor });
  };

  return (
    <Segmented
      vertical
      aria-label="Floor"
      className={cn(GLASS, "rounded-sm")}
      options={(three ? [ALL, ...labels] : labels).map((label) => ({
        id: label,
        label,
      }))}
      value={three && all ? ALL : (level.floor ?? "")}
      onValueChange={pick}
    />
  );
}
