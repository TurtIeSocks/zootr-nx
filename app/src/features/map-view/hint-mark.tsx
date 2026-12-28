import { memo } from "react";
import type { HintSource } from "@/bindings";
import { hintKey, saidText } from "@/lib/checks/hints";

/** Props for {@link HintMark}. */
interface HintMarkProps {
  hint: HintSource;
  r: number;
  picked: boolean;
  onPick: (hint: HintSource) => void;
  /** The pointer or focus came onto it, or left. */
  onHover?: (hint: HintSource | null) => void;
}

/** A hint, drawn round 0,0: a speech bubble, grey with "?" until read, then in the
 * hint colour. Memoized, as a check's pin is. */
export const HintMark = memo(function HintMark({
  hint,
  r,
  picked,
  onPick,
  onHover,
}: HintMarkProps) {
  const s = picked ? r * 1.3 : r;
  const label = hint.says
    ? `${hint.title}: ${hint.says.map(saidText).join(", ")}`
    : `${hint.title}, unread`;

  return (
    // biome-ignore lint/a11y/useSemanticElements: an SVG mark has no button element
    <g
      role="button"
      tabIndex={0}
      aria-label={label}
      data-pin={hintKey(hint.name)}
      data-read={hint.read}
      className="cursor-pointer"
      onClick={() => onPick(hint)}
      // Not while a drag pans the map.
      onPointerEnter={(e) => !e.buttons && onHover?.(hint)}
      onPointerLeave={() => onHover?.(null)}
      onFocus={() => onHover?.(hint)}
      onBlur={() => onHover?.(null)}
      onKeyDown={(e) => e.key === "Enter" && onPick(hint)}
    >
      <path
        d={`M ${-s} ${-s * 1.4} H ${s} V ${s * 0.4} H ${-s * 0.1} L ${-s * 0.6} ${s} V ${s * 0.4} H ${-s} Z`}
        fill={hint.read ? "var(--color-ap-ink)" : "var(--color-ink-faint)"}
        stroke="var(--color-surface)"
        strokeWidth={r * 0.25}
        strokeLinejoin="round"
      />
      {!hint.read && (
        <text
          y={-s * 0.5}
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
