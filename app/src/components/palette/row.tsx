import { Fragment, memo, useEffect, useRef } from "react";
import { Marked } from "@/components/palette/marked";
import { cn } from "@/lib/utils";
import type { PaletteAt } from "@/stores/moments-settings";
import { useShell } from "@/stores/shell";
import type { PaletteItem } from "./palette.types";

/** Props for {@link Row}. */
export interface RowProps {
  item: PaletteItem;
  words: string[];
  /** Which place's highlight it follows. */
  where: PaletteAt;
  /** Each called with this row's item. */
  onHover: (item: PaletteItem) => void;
  onRun: (item: PaletteItem) => void;
}

/** One result: its trail and title, and its line under them. Memoized: a
 * hover or a change elsewhere redraws only the rows it changes. Subscribes
 * to whether it is the one highlighted. */
export const Row = memo(function Row({
  item,
  words,
  where,
  onHover,
  onRun,
}: RowProps) {
  const current = useShell(
    (s) => s.settings?.palette?.[where]?.hit === item.id,
  );

  const ref = useRef<HTMLButtonElement>(null);

  const { icon: Icon, trail, title, body } = item;

  useEffect(() => {
    // The arrows can walk past the list's fold. Optional: jsdom lacks it.
    if (current) ref.current?.scrollIntoView?.({ block: "nearest" });
  }, [current]);

  return (
    <button
      ref={ref}
      type="button"
      tabIndex={-1}
      aria-current={current}
      onMouseDown={(e) => e.preventDefault()}
      onMouseMove={current ? undefined : () => onHover(item)}
      onClick={() => onRun(item)}
      className={cn(
        "mx-1 flex w-[calc(100%-0.5rem)] cursor-pointer items-center gap-2 rounded-md px-2 py-1.5 text-left text-[13px] hover:bg-surface-hover",
        current && "bg-primary-soft hover:bg-primary-soft",
        item.muted && "text-ink-muted",
      )}
    >
      <Icon
        aria-hidden
        className={cn(
          "size-4 shrink-0 text-ink-faint",
          current && "text-primary-ink",
        )}
      />
      <span className="flex min-w-0 flex-1 flex-col">
        {trail?.length ? (
          <span className="truncate text-[12px] text-ink-faint">
            {trail.map((t) => (
              <Fragment key={t}>
                <Marked text={t} words={words} />
                {" › "}
              </Fragment>
            ))}
            <Marked
              text={title}
              words={words}
              className={cn(
                "font-medium text-[13px]",
                !item.muted && "text-ink",
              )}
            />
          </span>
        ) : (
          <Marked text={title} words={words} />
        )}
        {body && (
          <Marked
            text={body}
            words={words}
            className="text-[12px] text-ink-muted"
          />
        )}
      </span>
    </button>
  );
});
