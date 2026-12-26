import { memo } from "react";
import type { Row } from "@/bindings";
import { Found } from "@/features/map-view/found";
import { KindIcon } from "@/features/map-view/kind-icon";
import { usePanel, usePanelStore } from "@/features/map-view/panel-store";
import { ICON } from "@/features/map-view/pin-icon";
import { RULE_LOOKS, ruleOf } from "@/features/map-view/rule-looks";
import {
  isKnown,
  type LookKind,
  lookOf,
  nameOf,
  standingLabel,
} from "@/lib/checks/rows";
import { KNOWN, lookClass } from "@/lib/checks/status-looks";
import { cn } from "@/lib/utils";
import { useUi } from "@/stores/ui";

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

/** The kind icon's colour where white won't do: dark mode's gold is too
 * light for it. */
const ICON_COLOURS: Partial<Record<LookKind | "undealt", string>> = {
  undealt: "var(--color-ink-muted)",
  skipped: "var(--color-surface)",
};

/** How a check stands, in words: "Available, known". */
const saidOf = (r: Row) =>
  `${standingLabel(r) ?? "unknown"}${isKnown(r) ? ", known" : ""}${r.unshuffled ? ", not shuffled" : ""}`;

/** One check: its kind's icon on a disc in its status's colour, or once
 * done what Link found there. A teal ring says Link knows its item, or a
 * twin's. In dev mode the disc takes the colour of
 * where its rule comes from, and a check the seed didn't deal is a
 * hollow, dashed disc. One the seed leaves unshuffled wears a dashed ring
 * in its own colour. Memoized: the map redraws when any pin comes or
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
  const showFound = useUi((s) => s.mapFound);

  const store = usePanelStore();

  const look = lookOf(row);
  const size = picked ? r * 1.5 : r;
  const kind = row.spot.kind;

  const got = look === "done" && (art ?? showFound) ? row.got : null;
  const found = got ? `, found ${row.spot.item_name}` : "";
  const hash = row.spot.hash;

  const undealt = usePanel((s) => s.dev.undealt.has(hash));
  const rule = usePanel((s) =>
    s.dev.on && s.dev.logic ? ruleOf(s.dev.logic.rules, hash) : null,
  );

  const said = undealt ? "not dealt" : saidOf(row);
  const known = [row, ...also].some(isKnown);

  // An undealt check's dashed ring still shows where its rule comes from.
  const colour = rule
    ? RULE_LOOKS[rule].className
    : undealt
      ? "text-ink-faint"
      : lookClass(look);

  return (
    // biome-ignore lint/a11y/useSemanticElements: an SVG mark has no button element
    <g
      role="button"
      tabIndex={0}
      aria-label={`${nameOf(row)}, ${said}${found}${rule ? `, rule: ${RULE_LOOKS[rule].label}` : ""}${also.map((o) => `; ${nameOf(o)}, ${saidOf(o)}`).join("")}`}
      data-pin={row.spot.hash}
      data-undealt={undealt || undefined}
      data-rule={rule ?? undefined}
      className={cn("cursor-pointer", colour)}
      // In dev mode a shift click adds it to the Selection card, or takes
      // it off.
      onClick={(e) => {
        const panel = store.getState();
        if (e.shiftKey && panel.dev.on) panel.toggle(hash);
        else onPick(row);
      }}
      // Not while a drag pans the map.
      onPointerEnter={(e) => !e.buttons && onHover?.(row)}
      onPointerLeave={() => onHover?.(null)}
      onFocus={() => onHover?.(row)}
      onBlur={() => onHover?.(null)}
      onKeyDown={(e) => e.key === "Enter" && onPick(row)}
    >
      <SelectedRing hash={hash} x={x} z={z} r={r} size={size} />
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
      {row.unshuffled && (
        <circle
          data-unshuffled
          cx={x}
          cy={z}
          r={size + r * 0.4}
          fill="none"
          stroke="currentColor"
          strokeWidth={r * 0.25}
          strokeDasharray={`${r * 0.5} ${r * 0.3}`}
        />
      )}
      {known && (
        // A ring in the eye's teal, outside the hint's when it has both.
        <circle
          data-known
          className={KNOWN.className}
          cx={x}
          cy={z}
          r={size + r * (row.hint ? 0.65 : 0.3)}
          fill="none"
          stroke="currentColor"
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
          <g color={ICON_COLOURS[undealt ? "undealt" : look] ?? "white"}>
            <KindIcon kind={kind} x={x} y={z} size={size * ICON} />
          </g>
        )
      )}
    </g>
  );
});

/** Props for {@link SelectedRing}. */
interface SelectedRingProps {
  hash: string;
  x: number;
  z: number;
  r: number;
  /** The pin's disc's radius. */
  size: number;
}

/** A dashed ring round a pin dev mode's Selection card holds. It
 * subscribes to whether its check is selected. */
function SelectedRing({ hash, x, z, r, size }: SelectedRingProps) {
  const selected = usePanel((s) => s.selected.has(hash));

  if (!selected) return null;

  return (
    <circle
      data-selected
      cx={x}
      cy={z}
      r={size + r * 0.65}
      fill="none"
      stroke="var(--color-focus)"
      strokeWidth={r * 0.25}
      strokeDasharray={`${r * 0.45} ${r * 0.25}`}
    />
  );
}
