import type { CheckStatus, Row } from "@/bindings";
import { nameOf, statusLabel } from "@/checks/rows";
import { statusClass } from "@/checks/status-looks";
import { cn } from "@/lib/utils";
import { statusOf, tally } from "@/map/levels";
import { arc } from "@/map/pie";

/** The order a pie's slices go round, from the top. */
const ORDER: CheckStatus[] = [
  "in_logic",
  "out_of_logic",
  "unknown",
  "never",
  "done",
];

/** Props for {@link CheckPin}. */
interface CheckPinProps {
  row: Row;
  x: number;
  z: number;
  r: number;
  picked: boolean;
  onPick: (row: Row) => void;
}

/** One check, in its status's colour. */
export function CheckPin({ row, x, z, r, picked, onPick }: CheckPinProps) {
  const status = statusOf(row);
  return (
    // biome-ignore lint/a11y/useSemanticElements: an SVG mark has no button element
    <g
      role="button"
      tabIndex={0}
      aria-label={`${nameOf(row)}, ${statusLabel(status) ?? "unknown"}`}
      className={cn("cursor-pointer", statusClass(status))}
      onClick={() => onPick(row)}
      onKeyDown={(e) => e.key === "Enter" && onPick(row)}
    >
      <title>{nameOf(row)}</title>
      <circle
        cx={x}
        cy={z}
        r={picked ? r * 1.5 : r}
        fill="currentColor"
        stroke="var(--color-surface)"
        strokeWidth={r * 0.3}
      />
    </g>
  );
}

/** Props for {@link LinkMark}. */
interface LinkMarkProps {
  x: number;
  z: number;
  r: number;
}

/** Where Link stands: a ring round a dot, apart from the checks' discs. */
export function LinkMark({ x, z, r }: LinkMarkProps) {
  return (
    <g className="pointer-events-none">
      <title>Link</title>
      <circle
        cx={x}
        cy={z}
        r={r}
        fill="none"
        stroke="var(--color-primary)"
        strokeWidth={r * 0.35}
      />
      <circle
        cx={x}
        cy={z}
        r={r * 0.45}
        fill="var(--color-primary)"
        stroke="var(--color-surface)"
        strokeWidth={r * 0.15}
      />
    </g>
  );
}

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
  return (
    // biome-ignore lint/a11y/useSemanticElements: an SVG mark has no button element
    <g
      role="button"
      tabIndex={0}
      aria-label={label}
      className={onOpen ? "cursor-pointer" : undefined}
      onClick={onOpen}
      onKeyDown={(e) => e.key === "Enter" && onOpen?.()}
    >
      <title>{label}</title>
      <circle cx={x} cy={z} r={r} fill="var(--color-surface)" />
      <Pie counts={counts} x={x} z={z} r={r} />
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
  );
}

/** Props for {@link Pie}. */
interface PieProps {
  counts: Partial<Record<CheckStatus, number>>;
  x: number;
  z: number;
  r: number;
}

/** Slices by status, clockwise from the top. */
function Pie({ counts, x, z, r }: PieProps) {
  const total = ORDER.reduce((n, s) => n + (counts[s] ?? 0), 0);
  if (total === 0) return null;
  let from = 0;
  return ORDER.filter((s) => counts[s]).map((s) => {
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
  });
}
