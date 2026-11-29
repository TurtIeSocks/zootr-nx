import type { MapState } from "@/bindings";
import { Segmented } from "@/components/ui/segmented";
import { GLASS } from "@/map/glass";
import { areaOf, isDungeon, type Level } from "@/map/levels";

/** Props for {@link FloorPicker} and {@link AgePicker}. */
interface PickerProps {
  state: MapState;
  level: Level;
  onLevel: (level: Level) => void;
}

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
      className={GLASS}
      options={[...floors]
        .reverse()
        .map((f) => ({ id: f.label, label: f.label }))}
      value={level.floor ?? ""}
      onValueChange={(floor) => onLevel({ ...level, floor })}
    />
  );
}

/** Child or adult: an area's map for that age, and only the checks that
 * age can get. On the world or in a dungeon, whose map is both ages', it
 * also picks the age the next area opens at. An age the area has no map
 * for can't be picked. */
export function AgePicker({ state, level, onLevel }: PickerProps) {
  const area = areaOf(state, level);
  const has = (age: 0 | 1) =>
    !area || isDungeon(area) || area.maps[age] !== null;
  return (
    <Segmented
      vertical
      aria-label="Age"
      className={GLASS}
      options={[
        { id: "0", label: "Child", disabled: !has(0) },
        { id: "1", label: "Adult", disabled: !has(1) },
      ]}
      value={String(level.age)}
      onValueChange={(age) => onLevel({ ...level, age: Number(age) as 0 | 1 })}
    />
  );
}
