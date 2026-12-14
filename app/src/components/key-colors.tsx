import { Fragment, type ReactNode } from "react";
import { GhostButton } from "@/components/buttons/ghost";

/** The colors a stream keys out, one click each. */
const KEY_COLORS = [
  { label: "Magenta", color: "#ff00ff" },
  { label: "Green", color: "#00ff00" },
] as const;

/** Props for {@link KeyColors}. */
interface KeyColorsProps {
  /** A key color was clicked. */
  onPick: (color: string) => void;
  /** After the shortcuts, a dot between: the picker they sit beside. */
  children?: ReactNode;
}

/** A dot between two of a row's items. */
const DOT = (
  <span aria-hidden className="text-ink-faint">
    ⋅
  </span>
);

/** The shortcuts beside a background picker: the two colors a stream is
 * likeliest to key out, and the picker itself after them when given. */
export function KeyColors({ onPick, children }: KeyColorsProps) {
  return (
    <div className="flex items-center gap-1">
      {KEY_COLORS.map(({ label, color }, i) => (
        <Fragment key={color}>
          {i > 0 && DOT}
          <GhostButton onClick={() => onPick(color)}>
            <span
              aria-hidden
              className="size-3 rounded-sm border border-line-strong"
              style={{ background: color }}
            />
            {label}
          </GhostButton>
        </Fragment>
      ))}
      {children && (
        <>
          {DOT}
          {children}
        </>
      )}
    </div>
  );
}
