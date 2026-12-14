import { useState } from "react";
import { schemeUrl } from "@/lib/platform";
import { useUi } from "@/stores/ui";

/** Props for {@link LinkMark}. */
interface LinkMarkProps {
  x: number;
  z: number;
  /** Half the arrow's length. */
  r: number;
  /** Which way Link faces, in radians: toward `(sin, cos)` in `(x, z)`. */
  yaw: number;
}

/** Where Link stands and which way he faces: an arrow in the colour the
 * settings pick with a cream rim, as the pause map draws him, over the
 * game's own shadow when its art is on. */
export function LinkMark({ x, z, r, yaw }: LinkMarkProps) {
  const [shadow, setShadow] = useState(true);

  // The arrow points up, -z, and turns clockwise: π - yaw faces it along
  // (sin yaw, cos yaw).
  const turn = 180 - (yaw * 180) / Math.PI;
  // The shadow's arrow fills the middle two fifths of its picture.
  const size = r * 5;

  return (
    <g className="pointer-events-none" transform={`rotate(${turn} ${x} ${z})`}>
      <title>Link</title>
      {shadow && (
        <image
          href={schemeUrl("zootr-map", "link_shadow.png")}
          x={x - size / 2}
          y={z - size / 2}
          width={size}
          height={size}
          onError={() => setShadow(false)}
        />
      )}
      <Arrow x={x} z={z} r={r} />
    </g>
  );
}

/** The arrow itself, in the colour the settings pick. It subscribes to that
 * colour. */
function Arrow({ x, z, r }: Pick<LinkMarkProps, "x" | "z" | "r">) {
  const color = useUi((s) => s.linkArrow);

  return (
    <path
      d={`M ${x} ${z - r} L ${x + r * 0.7} ${z + r * 0.75} L ${x} ${z + r * 0.4} L ${x - r * 0.7} ${z + r * 0.75} Z`}
      fill={color}
      stroke="#fff3dc"
      strokeWidth={r * 0.16}
      strokeLinejoin="round"
    />
  );
}
