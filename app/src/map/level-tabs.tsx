import type { MapState } from "@/bindings";
import { Button } from "@/components/ui/button";
import { Segmented } from "@/components/ui/segmented";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { areaOf, isDungeon, type Level, levelFor, WORLD } from "@/map/levels";

const AGES = [
  { id: "0", label: "Child" },
  { id: "1", label: "Adult" },
] as const;

/** Props for {@link LevelTabs}. */
interface LevelTabsProps {
  state: MapState;
  level: Level;
  onLevel: (level: Level) => void;
}

/** World, then an area, then its age or, in a dungeon, its floor. */
export function LevelTabs({ state, level, onLevel }: LevelTabsProps) {
  const area = areaOf(state, level);
  const areas = [...state.areas]
    .filter((a) => a.frame)
    .sort((a, b) => a.label.localeCompare(b.label));
  const floors =
    area && isDungeon(area) ? (state.floors[area.pictures[0]] ?? []) : [];
  const ages = area && !isDungeon(area) && area.maps.every((m) => m !== null);
  return (
    <>
      <Button
        size="sm"
        variant={area ? "ghost" : "secondary"}
        onClick={() => onLevel({ ...WORLD, age: level.age })}
      >
        World
      </Button>
      <Select
        value={area?.name ?? ""}
        onValueChange={(name) => {
          const picked = state.areas.find((a) => a.name === name);
          if (picked) onLevel(levelFor(state, picked, level.age));
        }}
      >
        <SelectTrigger className="h-7 w-48" aria-label="Area">
          <SelectValue placeholder="Pick an area" />
        </SelectTrigger>
        <SelectContent align="start">
          {areas.map((a) => (
            <SelectItem key={a.name} value={a.name}>
              {a.label}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
      {ages && (
        <Segmented
          options={AGES}
          value={String(level.age) as "0" | "1"}
          onValueChange={(age) =>
            onLevel({ ...level, age: Number(age) as 0 | 1 })
          }
        />
      )}
      {floors.length > 1 && (
        <Segmented
          options={floors.map((f) => ({ id: f.label, label: f.label }))}
          value={level.floor ?? ""}
          onValueChange={(floor) => onLevel({ ...level, floor })}
        />
      )}
    </>
  );
}
