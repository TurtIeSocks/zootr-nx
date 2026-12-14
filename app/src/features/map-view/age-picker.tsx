import { Segmented } from "@/components/ui/segmented";
import { GLASS } from "@/features/map-view/glass";
import type { PickerProps } from "@/features/map-view/picker-props";
import { areaOf, isDungeon } from "@/lib/map/levels";
import { cn } from "@/lib/utils";
import { useUi } from "@/stores/ui";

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
      className={cn(GLASS, "rounded-sm")}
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
