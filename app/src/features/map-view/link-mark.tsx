import { Facing } from "@/features/map-view/facing";
import { LinkShadow } from "@/features/map-view/link-shadow";
import { useUi } from "@/stores/ui";

/** Props for {@link LinkMark}. */
interface LinkMarkProps {
  /** Half the arrow's length. */
  r: number;
  /** Which way Link faces, in radians: toward `(sin, cos)` in `(x, z)`. */
  yaw: number;
}

/** Where Link stands, drawn round 0,0, and which way he faces: an arrow in the colour the
 * settings pick with a cream rim, as the pause map draws him, over the
 * game's own shadow when its art is on. */
export function LinkMark({ r, yaw }: LinkMarkProps) {
  // The shadow's arrow fills the middle two fifths of its picture.
  const size = r * 5;

  return (
    <g className="pointer-events-none">
      <title>Link</title>
      <Facing way={Math.PI / 2 - yaw}>
        {/* The arrow points up. */}
        <g transform="rotate(90)">
          <LinkShadow size={size} />
          <Arrow r={r} />
        </g>
      </Facing>
    </g>
  );
}

/** The arrow itself, in the colour the settings pick. It subscribes to that
 * colour. */
function Arrow({ r }: Pick<LinkMarkProps, "r">) {
  const color = useUi((s) => s.linkArrow);

  return (
    <path
      d={`M 0 ${-r} L ${r * 0.7} ${r * 0.75} L 0 ${r * 0.4} L ${-r * 0.7} ${r * 0.75} Z`}
      fill={color}
      stroke="#fff3dc"
      strokeWidth={r * 0.16}
      strokeLinejoin="round"
    />
  );
}
