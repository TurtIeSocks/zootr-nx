import { useState } from "react";
import { schemeUrl } from "@/lib/platform";

/** Props for {@link LinkShadow}. */
interface LinkShadowProps {
  x: number;
  z: number;
  /** The picture's side. */
  size: number;
}

/** The game's own shadow under Link's arrow: nothing once its art fails to
 * load. */
export function LinkShadow({ x, z, size }: LinkShadowProps) {
  const [shadow, setShadow] = useState(true);

  if (!shadow) return null;

  return (
    <image
      href={schemeUrl("zootr-map", "link_shadow.png")}
      x={x - size / 2}
      y={z - size / 2}
      width={size}
      height={size}
      onError={() => setShadow(false)}
    />
  );
}
