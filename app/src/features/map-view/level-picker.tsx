import type { MapState } from "@/bindings";
import { Segmented } from "@/components/ui/segmented";
import { GLASS } from "@/features/map-view/glass";
import { areaOf, isDungeon, type Level } from "@/lib/map/levels";
import { useUi } from "@/stores/ui";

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

/** Auto, child or adult: an area's map for that age, and only the checks
 * that age can get. Auto takes Link's age in the running game. On the world
 * or in a dungeon, whose map is both ages', it also picks the age the next
 * area opens at. An age the area has no map for can't be picked. */
export function AgePicker({ state, level, onLevel }: PickerProps) {
  const [auto, setAuto] = useUi.usePath("mapAuto");
  const area = areaOf(state, level);
  const has = (age: 0 | 1) =>
    !area || isDungeon(area) || area.maps[age] !== null;
  return (
    <Segmented
      vertical
      aria-label="Age"
      className={GLASS}
      options={[
        { id: "auto", label: "Auto" },
        { id: "0", label: "Child", disabled: !has(0) },
        { id: "1", label: "Adult", disabled: !has(1) },
      ]}
      value={auto ? "auto" : String(level.age)}
      onValueChange={(id) => {
        setAuto(id === "auto");
        if (id !== "auto") onLevel({ ...level, age: Number(id) as 0 | 1 });
      }}
    />
  );
}
