import type { PaletteAt } from "@/stores/moments-settings";
import type { PaletteItem, Shown } from "./palette.types";
import { Row, type RowProps } from "./row";

/** Props for {@link Group}. */
interface GroupProps<T> {
  shown: Shown<T>;
  words: string[];
  where: PaletteAt;
  onHover: (item: T) => void;
  onRun: (item: T) => void;
  /** Shows the rest: a click on the "+N more" line. */
  onMore?: () => void;
}

/** A group's heading, its items, and how many it leaves out. */
export function Group<T extends PaletteItem>({
  shown: { group, items, more },
  words,
  where,
  onHover,
  onRun,
  onMore,
}: GroupProps<T>) {
  return (
    <div>
      <h3 className="px-3 pt-2 pb-1 font-semibold text-[11px] text-ink-faint uppercase tracking-wide">
        {group.title}
      </h3>
      <ul aria-label={group.title}>
        {items.map((item) => (
          <li key={item.id}>
            <Row
              item={item}
              words={words}
              where={where}
              // A row only ever hands back its own item, a T.
              onHover={onHover as RowProps["onHover"]}
              onRun={onRun as RowProps["onRun"]}
            />
          </li>
        ))}
      </ul>
      {more > 0 &&
        (onMore ? (
          <button
            type="button"
            tabIndex={-1}
            onMouseDown={(e) => e.preventDefault()}
            onClick={onMore}
            className="mx-1 cursor-pointer rounded px-3 pt-0.5 pb-1 text-[12px] text-ink-faint hover:text-ink"
          >
            +{more} more
          </button>
        ) : (
          <p className="px-4 pt-0.5 pb-1 text-[12px] text-ink-faint">
            +{more} more
          </p>
        ))}
    </div>
  );
}
