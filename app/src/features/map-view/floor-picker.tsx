import { Segmented } from "@/components/ui/segmented";
import { GLASS } from "@/features/map-view/glass";
import type { PickerProps } from "@/features/map-view/picker-props";
import { areaOf, isDungeon } from "@/lib/map/levels";
import { cn } from "@/lib/utils";

/** A dungeon's floors, the highest on top, as the game stacks them down
 * its map's left side. Nothing for one floor, or outside a dungeon. */
export function FloorPicker({ state, level, onLevel }: PickerProps) {
  const area = areaOf(state, level);
  const floors =
    area && isDungeon(area) ? (state.floors[area.pictures[0]] ?? []) : [];

  if (floors.length < 2) return null;

  return (
    <Segmented
      vertical
      aria-label="Floor"
      className={cn(GLASS, "rounded-sm")}
      options={[...floors]
        .reverse()
        .map((f) => ({ id: f.label, label: f.label }))}
      value={level.floor ?? ""}
      onValueChange={(floor) => onLevel({ ...level, floor })}
    />
  );
}
