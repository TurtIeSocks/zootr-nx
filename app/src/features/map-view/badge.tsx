import type { Row } from "@/bindings";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { arc } from "@/features/map-view/pie";
import type { StatusKind } from "@/lib/checks/rows";
import { statusClass } from "@/lib/checks/status-looks";
import { tally } from "@/lib/map/levels";

/** The order a pie's slices go round, from the top. */
const ORDER: StatusKind[] = ["in_logic", "needs", "unknown", "done"];

/** Props for {@link Badge}. */
interface BadgeProps {
  /** What its checks stand at, drawn as a pie round it. */
  rows: Row[];
  x: number;
  z: number;
  r: number;
  /** Its text: how many remain, or `?` for a door not yet seen. */
  text: string;
  label: string;
  onOpen?: () => void;
}

/** A place holding checks (an area on the world map, a dungeon's door):
 * a pie of its checks by status round its count. */
export function Badge({ rows, x, z, r, text, label, onOpen }: BadgeProps) {
  const counts = tally(rows);
  // Slices by status, clockwise from the top.
  const total = ORDER.reduce((n, s) => n + (counts[s] ?? 0), 0);
  let from = 0;

  return (
    <Tooltip>
      <TooltipTrigger asChild>
        {/* biome-ignore lint/a11y/useSemanticElements: an SVG mark has no button element */}
        <g
          role="button"
          tabIndex={0}
          aria-label={label}
          className={onOpen ? "cursor-pointer" : undefined}
          onClick={onOpen}
          onKeyDown={(e) => e.key === "Enter" && onOpen?.()}
        >
          <circle cx={x} cy={z} r={r} fill="var(--color-surface)" />
          {total > 0 &&
            ORDER.filter((s) => counts[s]).map((s) => {
              const share = (counts[s] ?? 0) / total;
              const slice = { s, from, to: from + share };
              from += share;
              return (
                <path
                  key={s}
                  d={arc(x, z, r, slice.from, slice.to)}
                  fill="currentColor"
                  className={statusClass(s)}
                />
              );
            })}
          <circle cx={x} cy={z} r={r * 0.62} fill="var(--color-surface)" />
          <text
            x={x}
            y={z}
            fontSize={r * 0.9}
            textAnchor="middle"
            dominantBaseline="central"
            className="fill-ink font-semibold"
          >
            {text}
          </text>
        </g>
      </TooltipTrigger>
      <TooltipContent>{label}</TooltipContent>
    </Tooltip>
  );
}
