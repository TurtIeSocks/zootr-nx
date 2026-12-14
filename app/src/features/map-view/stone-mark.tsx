import { memo } from "react";
import type { Stone } from "@/bindings";
import { stoneKey, stoneText } from "@/lib/checks/stones";

/** Props for {@link StoneMark}. */
interface StoneMarkProps {
  stone: Stone;
  x: number;
  z: number;
  r: number;
  picked: boolean;
  onPick: (stone: Stone) => void;
  /** The pointer or focus came onto it, or left. */
  onHover?: (stone: Stone | null) => void;
}

/** A gossip stone: a speech bubble, grey with "?" until read, then in the
 * hint colour. Memoized, as a check's pin is. */
export const StoneMark = memo(function StoneMark({
  stone,
  x,
  z,
  r,
  picked,
  onPick,
  onHover,
}: StoneMarkProps) {
  const s = picked ? r * 1.3 : r;
  const label = stone.hint
    ? `Gossip stone: ${stoneText(stone.hint)}`
    : "Gossip stone, unread";

  return (
    // biome-ignore lint/a11y/useSemanticElements: an SVG mark has no button element
    <g
      role="button"
      tabIndex={0}
      aria-label={label}
      data-pin={stoneKey(stone.name)}
      data-read={stone.read}
      className="cursor-pointer"
      onClick={() => onPick(stone)}
      // Not while a drag pans the map.
      onPointerEnter={(e) => !e.buttons && onHover?.(stone)}
      onPointerLeave={() => onHover?.(null)}
      onFocus={() => onHover?.(stone)}
      onBlur={() => onHover?.(null)}
      onKeyDown={(e) => e.key === "Enter" && onPick(stone)}
    >
      <path
        d={`M ${x - s} ${z - s * 1.4} H ${x + s} V ${z + s * 0.4} H ${x - s * 0.1} L ${x - s * 0.6} ${z + s} V ${z + s * 0.4} H ${x - s} Z`}
        fill={stone.read ? "var(--color-ap-ink)" : "var(--color-ink-faint)"}
        stroke="var(--color-surface)"
        strokeWidth={r * 0.25}
        strokeLinejoin="round"
      />
      {!stone.read && (
        <text
          x={x}
          y={z - s * 0.5}
          fontSize={s * 1.4}
          textAnchor="middle"
          dominantBaseline="central"
          fill="white"
          className="font-semibold"
        >
          ?
        </text>
      )}
    </g>
  );
});
