import type { Row } from "@/bindings";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { KnownMark } from "@/features/map-view/known-mark";
import { arc } from "@/features/map-view/pie";
import { type LookKind, tally } from "@/lib/checks/rows";
import { lookClass } from "@/lib/checks/status-looks";

/** The order a pie's slices go round, from the top. */
const ORDER: LookKind[] = ["in_logic", "needs", "unknown", "skipped", "done"];

/** Props for {@link Badge}. */
interface BadgeProps {
  /** What its checks stand at, drawn as a pie round it. */
  rows: Row[];
  /** The hints there not yet read: a slice of their own, in the hint
   * line's purple. */
  hints?: number;
  x: number;
  z: number;
  r: number;
  /** Its text: how many remain, or `?` for a door not yet seen. */
  text: string;
  label: string;
  onOpen?: () => void;
  /** Logic says Link can't get in: a padlock on its top right. */
  locked?: boolean;
}

/** A place holding checks (an area on the world map, a dungeon's door):
 * a pie of its checks by status and its hints not yet read round its
 * count, with an eye when Link knows any of them. */
export function Badge({
  rows,
  hints = 0,
  x,
  z,
  r,
  text,
  label,
  onOpen,
  locked,
}: BadgeProps) {
  const counts = tally(rows);
  const said = counts.known ? `${label}, ${counts.known} known` : label;
  // Slices by status, clockwise from the top.
  const total = ORDER.reduce((n, s) => n + (counts[s] ?? 0), hints);
  let from = 0;
  // The padlock's spot and size, over the ring's top right.
  const [lx, lz, lr] = [x + r * 0.78, z - r * 0.78, r * 0.42];
  const ls = lr * 0.62;

  return (
    <Tooltip>
      <TooltipTrigger asChild>
        {/* biome-ignore lint/a11y/useSemanticElements: an SVG mark has no button element */}
        <g
          role="button"
          tabIndex={0}
          aria-label={said}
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
                  className={lookClass(s)}
                />
              );
            })}
          {hints > 0 && (
            <path
              data-hints
              d={arc(x, z, r, from, from + hints / total)}
              fill="var(--color-ap-ink)"
            />
          )}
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
          {!!counts.known && <KnownMark x={x} z={z} r={r} />}
          {locked && (
            // A padlock on a disc of the surface, so it reads over the pie.
            <g data-locked className="text-ink">
              <circle cx={lx} cy={lz} r={lr} fill="var(--color-surface)" />
              <path
                d={`M${lx - ls * 0.5} ${lz - ls * 0.05}v${-ls * 0.35}a${ls * 0.5} ${ls * 0.5} 0 0 1 ${ls} 0v${ls * 0.35}`}
                fill="none"
                stroke="currentColor"
                strokeWidth={lr * 0.16}
              />
              <rect
                x={lx - ls * 0.72}
                y={lz - ls * 0.05}
                width={ls * 1.44}
                height={ls}
                rx={ls * 0.15}
                fill="currentColor"
              />
            </g>
          )}
        </g>
      </TooltipTrigger>
      <TooltipContent>{said}</TooltipContent>
    </Tooltip>
  );
}
