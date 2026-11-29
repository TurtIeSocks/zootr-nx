import type { MapState } from "@/bindings";
import { Segmented } from "@/components/ui/segmented";
import { cn } from "@/lib/utils";
import { GLASS } from "@/map/glass";
import { areaOf, isDungeon, type Level } from "@/map/levels";

const AGES = [
  { id: "0", label: "Child" },
  { id: "1", label: "Adult" },
] as const;

/** Props for {@link LevelPicker}. */
interface LevelPickerProps {
  state: MapState;
  level: Level;
  onLevel: (level: Level) => void;
}

/** A dungeon's floors, the highest on top, or an area's two ages, stacked
 * for the map's corner. Nothing where there's only one. */
export function LevelPicker({ state, level, onLevel }: LevelPickerProps) {
  const area = areaOf(state, level);
  if (!area) return null;
  if (isDungeon(area)) {
    const floors = state.floors[area.pictures[0]] ?? [];
    if (floors.length < 2) return null;
    return (
      <Segmented
        vertical
        aria-label="Floor"
        className={GLASS}
        options={[...floors]
          .reverse()
          .map((f) => ({ id: f.label, label: f.label }))}
        value={level.floor ?? ""}
        onValueChange={(floor) => onLevel({ ...level, floor })}
      />
    );
  }
  if (area.maps.some((m) => m === null)) return null;
  return (
    <Segmented
      vertical
      aria-label="Age"
      className={cn(GLASS)}
      options={AGES}
      value={String(level.age) as "0" | "1"}
      onValueChange={(age) => onLevel({ ...level, age: Number(age) as 0 | 1 })}
    />
  );
}
