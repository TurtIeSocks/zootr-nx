import { type ComponentProps, useLayoutEffect, useRef, useState } from "react";
import { cn } from "@/lib/utils";

export interface BaseOption {
  id: unknown;
  label: string;
  /** This one option can't be picked. */
  disabled?: boolean;
}

interface Props<T extends BaseOption>
  extends Omit<ComponentProps<"div">, "onChange"> {
  options: readonly T[];
  value: T["id"] | undefined;
  onValueChange: (id: T["id"]) => void;
  /** Stretch to the container with equal segments. */
  full?: boolean;
  /** Every option can't be picked. */
  disabled?: boolean;
  /** Stacked top to bottom, as over a map's corner. */
  vertical?: boolean;
}

/** Two to four short options, the picked one riding a sliding indicator.
 * Each option is a pressed or unpressed button. */
export function Segmented<T extends BaseOption>({
  options,
  value,
  onValueChange,
  full,
  disabled,
  vertical,
  className,
  ...props
}: Props<T>) {
  const track = useRef<HTMLDivElement>(null);
  /** The indicator's offset and size along the row or the stack. */
  const [at, setAt] = useState<{ from: number; size: number }>();

  // Fonts loading or the row reflowing move the segments, so it follows them.
  // biome-ignore lint/correctness/useExhaustiveDependencies: measures again when the pick or the options change
  useLayoutEffect(() => {
    const el = track.current;
    if (!el) return;
    const measure = () => {
      const picked = el.querySelector<HTMLElement>("[aria-pressed=true]");
      const next =
        picked === null
          ? undefined
          : vertical
            ? { from: picked.offsetTop, size: picked.offsetHeight }
            : { from: picked.offsetLeft, size: picked.offsetWidth };
      // The same numbers are the same place. A fresh object per measure
      // redraws the picker on every beat of a parent that polls.
      setAt((was) =>
        was?.from === next?.from && was?.size === next?.size ? was : next,
      );
    };
    measure();
    if (typeof ResizeObserver === "undefined") return;
    const watch = new ResizeObserver(measure);
    watch.observe(el);
    return () => watch.disconnect();
  }, [value, options, vertical]);

  return (
    // biome-ignore lint/a11y/useSemanticElements: a fieldset is for form controls, this groups toggle buttons
    <div
      role="group"
      ref={track}
      className={cn(
        "relative inline-flex rounded-md bg-surface-sunken p-0.5 shadow-[inset_0_0_0_1px_var(--line)]",
        full && "flex",
        vertical && "flex-col",
        className,
      )}
      {...props}
    >
      {at && (
        <span
          aria-hidden
          className={cn(
            "absolute rounded-sm bg-surface-raised shadow-[var(--shadow-xs),0_0_0_1px_var(--line)] duration-(--duration-base) ease-spring",
            vertical
              ? "top-0 right-0.5 left-0.5 transition-[transform,height]"
              : "top-0.5 bottom-0.5 left-0 transition-[transform,width]",
          )}
          style={
            vertical
              ? { transform: `translateY(${at.from}px)`, height: at.size }
              : { transform: `translateX(${at.from}px)`, width: at.size }
          }
        />
      )}
      {options.map((o) => (
        <button
          key={`${o.id}`}
          type="button"
          aria-pressed={o.id === value}
          disabled={disabled || o.disabled}
          onClick={() => onValueChange(o.id)}
          className={cn(
            "relative z-1 h-6.5 cursor-pointer whitespace-nowrap rounded-sm px-3 font-medium text-[12.5px] text-ink-muted transition-colors duration-(--duration-fast) ease-out enabled:hover:text-ink aria-pressed:text-ink disabled:cursor-not-allowed disabled:opacity-45",
            full && "flex-1",
          )}
        >
          {o.label}
        </button>
      ))}
    </div>
  );
}
