import type { MapState } from "@/bindings";
import { useVariant } from "@/features/map-view/use-variant";
import type { Box, Level } from "@/lib/map/levels";
import { schemeUrl } from "@/lib/platform";

/** Props for {@link FloorImages}. */
interface FloorImagesProps {
  state: MapState;
  level: Level;
  frame: Box;
  /** The level's pictures: a dungeon floor's first way, none unseen. */
  pictures: string[];
  /** A picture didn't load. */
  onMissing: (name: string) => void;
}

/** The level's pictures, bottom to top: a dungeon floor's in the way its
 * picker chose. */
export function FloorImages({
  state,
  level,
  frame,
  pictures,
  onMissing,
}: FloorImagesProps) {
  const variant = useVariant(state, level);

  const shown = pictures.length > 0 && variant ? variant.layers : pictures;

  return shown.map((name) => (
    <image
      key={name}
      data-ground
      href={schemeUrl("zootr-map", `${name}.png`)}
      x={frame[0]}
      y={frame[1]}
      width={frame[2]}
      height={frame[3]}
      preserveAspectRatio="none"
      onError={() => onMissing(name)}
    />
  ));
}
