import { Globe, Snowflake } from "lucide-react";
import { memo, useState } from "react";
import type { Glyph, Got, Row, Stone } from "@/bindings";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { KindIcon } from "@/features/map-view/check-icons";
import { usePanel } from "@/features/map-view/panel-store";
import { arc } from "@/features/map-view/pie";
import { RULE_LOOKS, ruleOf } from "@/features/map-view/rule-looks";
import { fallbackIcon, iconUrl } from "@/features/tracker";
import { nameOf, type StatusKind, statusLabel } from "@/lib/checks/rows";
import { statusClass } from "@/lib/checks/status-looks";
import { stoneKey, stoneText } from "@/lib/checks/stones";
import { statusOf, tally } from "@/lib/map/levels";
import { schemeUrl } from "@/lib/platform";
import { cn } from "@/lib/utils";
import { useItems } from "@/stores/items";
import { useUi } from "@/stores/ui";

/** The order a pie's slices go round, from the top. */
const ORDER: StatusKind[] = ["in_logic", "needs", "unknown", "done"];

/** Props for {@link CheckPin}. */
interface CheckPinProps {
  row: Row;
  /** The other checks on the same spot: the label names them too. */
  also?: Row[];
  x: number;
  z: number;
  r: number;
  picked: boolean;
  onPick: (row: Row) => void;
  /** The pointer or focus came onto it, or left. */
  onHover?: (row: Row | null) => void;
  /** Draws what a done check gave whatever the map's setting says. */
  art?: boolean;
}

const NONE_ROWS: Row[] = [];

/** How wide a pin's icon is, against its disc's radius. */
const ICON = 1.35;

/** One check: its kind's icon on a disc in its status's colour, or once
 * done what Link found there. In dev mode the disc takes the colour of
 * where its rule comes from, and a check the seed didn't deal is a
 * hollow, dashed disc. Memoized: the map redraws when any pin comes or
 * goes, and only the pins whose own props changed redraw with it. */
export const CheckPin = memo(function CheckPin({
  row,
  also = NONE_ROWS,
  x,
  z,
  r,
  picked,
  onPick,
  onHover,
  art,
}: CheckPinProps) {
  const status = statusOf(row);
  const size = picked ? r * 1.5 : r;
  const kind = row.spot.kind;
  const showFound = useUi((s) => s.mapFound);
  const got = status === "done" && (art ?? showFound) ? row.got : null;
  const found = got ? `, found ${row.spot.item_name}` : "";
  const hash = row.spot.hash;
  const undealt = usePanel((s) => s.dev.undealt.has(hash));
  const said = undealt ? "not dealt" : (statusLabel(status) ?? "unknown");
  const rule = usePanel((s) =>
    s.dev.on && s.dev.logic ? ruleOf(s.dev.logic.rules, hash) : null,
  );
  // An undealt check's dashed ring still shows where its rule comes from.
  const colour = rule
    ? RULE_LOOKS[rule].className
    : undealt
      ? "text-ink-faint"
      : statusClass(status);
  return (
    // biome-ignore lint/a11y/useSemanticElements: an SVG mark has no button element
    <g
      role="button"
      tabIndex={0}
      aria-label={`${nameOf(row)}, ${said}${found}${rule ? `, rule: ${RULE_LOOKS[rule].label}` : ""}${also.map((o) => `; ${nameOf(o)}, ${statusLabel(statusOf(o)) ?? "unknown"}`).join("")}`}
      data-pin={row.spot.hash}
      data-undealt={undealt || undefined}
      data-rule={rule ?? undefined}
      className={cn("cursor-pointer", colour)}
      onClick={() => onPick(row)}
      // Not while a drag pans the map.
      onPointerEnter={(e) => !e.buttons && onHover?.(row)}
      onPointerLeave={() => onHover?.(null)}
      onFocus={() => onHover?.(row)}
      onBlur={() => onHover?.(null)}
      onKeyDown={(e) => e.key === "Enter" && onPick(row)}
    >
      {row.hint && (
        // A ring round the rim, in the hint line's purple: the room hints at it.
        <circle
          data-hint
          cx={x}
          cy={z}
          r={size + r * 0.3}
          fill="none"
          stroke="var(--color-ap-ink)"
          strokeWidth={r * 0.3}
        />
      )}
      <circle
        cx={x}
        cy={z}
        r={size}
        fill={undealt ? "var(--color-surface)" : "currentColor"}
        stroke={undealt ? "currentColor" : "var(--color-surface)"}
        strokeWidth={r * 0.3}
        strokeDasharray={undealt ? `${r * 0.5} ${r * 0.3}` : undefined}
      />
      {got ? (
        <Found got={got} x={x} z={z} size={size} />
      ) : (
        kind && (
          <g color={undealt ? "var(--color-ink-muted)" : "white"}>
            <KindIcon kind={kind} x={x} y={z} size={size * ICON} />
          </g>
        )
      )}
    </g>
  );
});

/** Props for {@link Found}. */
interface FoundProps {
  got: Got;
  x: number;
  z: number;
  /** The disc's radius. */
  size: number;
}

/** What Link found, on a disc of radius `size` at `(x, z)`. */
function Found({ got, x, z, size }: FoundProps) {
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
  const color = useUi((s) => s.linkArrow);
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
      <path
        d={`M ${x} ${z - r} L ${x + r * 0.7} ${z + r * 0.75} L ${x} ${z + r * 0.4} L ${x - r * 0.7} ${z + r * 0.75} Z`}
        fill={color}
        stroke="#fff3dc"
        strokeWidth={r * 0.16}
        strokeLinejoin="round"
      />
    </g>
  );
}

/** Props for {@link ExitMark}. */
interface ExitMarkProps {
  x: number;
  z: number;
  r: number;
  /** Which way is out, in radians from +x toward +z. */
  out: number;
  /** The area it leads to. */
  label: string;
  onOpen: () => void;
}

/** A way into a neighbouring area: an arrow pointing out, named. */
export function ExitMark({ x, z, r, out, label, onOpen }: ExitMarkProps) {
  // The name sits on the map's side of the arrow, where it isn't cut off.
  const right = Math.cos(out) < 0;
  return (
    // biome-ignore lint/a11y/useSemanticElements: an SVG mark has no button element
    <g
      role="button"
      tabIndex={0}
      aria-label={`To ${label}`}
      className="cursor-pointer"
      onClick={onOpen}
      onKeyDown={(e) => e.key === "Enter" && onOpen()}
    >
      <circle
        cx={x}
        cy={z}
        r={r}
        fill="var(--color-surface)"
        stroke="var(--color-line-strong)"
        strokeWidth={r * 0.12}
      />
      <path
        d={`M ${x - r * 0.25} ${z - r * 0.45} L ${x + r * 0.35} ${z} L ${x - r * 0.25} ${z + r * 0.45}`}
        transform={`rotate(${(out * 180) / Math.PI} ${x} ${z})`}
        fill="none"
        stroke="var(--color-ink)"
        strokeWidth={r * 0.18}
        strokeLinecap="round"
        strokeLinejoin="round"
      />
      <text
        x={right ? x + r * 1.4 : x - r * 1.4}
        y={z}
        fontSize={r * 0.95}
        textAnchor={right ? "start" : "end"}
        dominantBaseline="central"
        stroke="var(--color-surface)"
        strokeWidth={r * 0.35}
        paintOrder="stroke"
        className="fill-ink font-medium"
      >
        {label}
      </text>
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
      </TooltipTrigger>
      <TooltipContent>{label}</TooltipContent>
    </Tooltip>
  );
}

/** Props for {@link Pie}. */
interface PieProps {
  counts: Partial<Record<StatusKind, number>>;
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
