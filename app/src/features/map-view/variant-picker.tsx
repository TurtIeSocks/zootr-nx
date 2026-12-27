import type { MapState } from "@/bindings";
import { Segmented } from "@/components/ui/segmented";
import { FollowMark } from "@/features/map-view/follow-mark";
import { GLASS } from "@/features/map-view/glass";
import { useVariant } from "@/features/map-view/use-variant";
import { axisOf, floorOf, pickByHand } from "@/features/map-view/variants";
import type { Level } from "@/lib/map/levels";
import { cn } from "@/lib/utils";

/** Props for {@link VariantPicker}. */
interface VariantPickerProps {
  state: MapState;
  level: Level;
}

/** The ways the game draws the dungeon floor shown, under its floors: the
 * Water Temple's level (L3, the highest, on top) and the floor's state, each
 * by the game's number, under the mark that follows the running game.
 * Nothing for a floor drawn one way. The flat map changes its pictures
 * alone, and the 3D one its ground and water. */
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
      <FollowMark state={state} level={level} />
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
            pickByHand(state, at.dungeon, at.floor.label, n, variant.state)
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
            pickByHand(state, at.dungeon, at.floor.label, variant.water, n)
          }
        />
      )}
    </>
  );
}
