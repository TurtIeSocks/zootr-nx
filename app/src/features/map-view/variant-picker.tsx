import type { MapState } from "@/bindings";
import { Segmented } from "@/components/ui/segmented";
import { GLASS } from "@/features/map-view/glass";
import { useVariant } from "@/features/map-view/use-variant";
import {
  axisOf,
  floorOf,
  stateKey,
  waterKey,
} from "@/features/map-view/variants";
import type { Level } from "@/lib/map/levels";
import { cn } from "@/lib/utils";
import { useShell } from "@/stores/shell";

/** Props for {@link VariantPicker}. */
interface VariantPickerProps {
  state: MapState;
  level: Level;
}

/** The ways the game draws the dungeon floor shown, under its floors: the
 * Water Temple's level (L3, the highest, on top) and the floor's state, each
 * by the game's number. Nothing for a floor drawn one way. Only the
 * pictures change. */
export function VariantPicker({ state, level }: VariantPickerProps) {
  const variant = useVariant(state, level);

  const at = floorOf(state, level);
  const variants = at?.floor.variants ?? [];
  const levels = axisOf(variants, "water");
  const states = axisOf(
    variants.filter((v) => v.water === variant?.water),
    "state",
  );

  if (!at || !variant || variants.length < 2) return null;

  return (
    <>
      {levels.length > 1 && (
        <Segmented
          vertical
          aria-label="Water level"
          className={cn(GLASS, "rounded-sm")}
          options={[...levels]
            .reverse()
            .map((n) => ({ id: n, label: `L${n}` }))}
          value={variant.water ?? undefined}
          onValueChange={(n) =>
            useShell.setPath(
              `pages.mapVariants.water.${waterKey(state, at.dungeon)}`,
              n,
            )
          }
        />
      )}
      {states.length > 1 && (
        <Segmented
          vertical
          aria-label="State"
          className={cn(GLASS, "rounded-sm")}
          options={states.map((n) => ({ id: n, label: `S${n}` }))}
          value={variant.state ?? undefined}
          onValueChange={(n) =>
            useShell.setPath(
              `pages.mapVariants.state.${stateKey(state, at.dungeon, at.floor.label)}`,
              n,
            )
          }
        />
      )}
    </>
  );
}
