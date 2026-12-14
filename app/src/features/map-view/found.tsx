import { Globe, Snowflake } from "lucide-react";
import { useState } from "react";
import type { Glyph, Got } from "@/bindings";
import { ICON } from "@/features/map-view/pin-icon";
import { fallbackIcon, iconUrl } from "@/features/tracker";
import { useItems } from "@/stores/items";

/** Props for {@link Found}. */
interface FoundProps {
  got: Got;
  x: number;
  z: number;
  /** The disc's radius. */
  size: number;
}

/** What Link found, on a disc of radius `size` at `(x, z)`. */
export function Found({ got, x, z, size }: FoundProps) {
  const icon = size * ICON;
  const mark = { x: x - icon / 2, y: z - icon / 2, size: icon };

  if (got.kind === "trap") {
    return (
      <Snowflake {...mark} color="white" aria-hidden pointerEvents="none" />
    );
  }

  if (got.kind === "elsewhere") {
    return (
      <Globe
        {...mark}
        className="text-ap-ink"
        aria-hidden
        pointerEvents="none"
      />
    );
  }

  return (
    <FoundItem
      key={got.icon}
      icon={got.icon}
      glyph={got.glyph}
      x={x}
      z={z}
      size={size}
    />
  );
}

/** Props for {@link FoundItem}. */
interface FoundItemProps extends Omit<FoundProps, "got"> {
  icon: string;
  glyph: Glyph;
}

/** An item's art in plain SVG, since WebKit misdraws a `foreignObject`
 * once the map's zoom scales it: the dump's icon filling the disc, else
 * the Items tab's own glyph. */
function FoundItem({ icon, glyph, x, z, size }: FoundItemProps) {
  const game = useItems((s) => s.art === "game");

  const [broken, setBroken] = useState(false);

  if (game && !broken) {
    return (
      <image
        href={iconUrl(icon)}
        x={x - size}
        y={z - size}
        width={size * 2}
        height={size * 2}
        aria-hidden
        pointerEvents="none"
        onError={() => setBroken(true)}
      />
    );
  }

  const Icon = fallbackIcon(glyph);
  const s = size * ICON;

  return (
    <Icon
      x={x - s / 2}
      y={z - s / 2}
      size={s}
      color="white"
      aria-hidden
      pointerEvents="none"
    />
  );
}
