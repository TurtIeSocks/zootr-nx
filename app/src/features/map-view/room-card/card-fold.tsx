import type { ReactNode } from "react";
import { Disclosure } from "@/components/disclosure";
import type { CardFoldId } from "@/stores/moments-pages";
import { useShell } from "@/stores/shell";

/** Props for {@link CardFold}. */
interface CardFoldProps {
  id: CardFoldId;
  name: string;
  /** How many rows it holds. */
  count: number;
  /** Said in place of the rows when there are none. Without it an empty
   * section isn't shown. */
  none?: string;
  /** The rows, each an `li`. */
  children: ReactNode;
}

/** One of the card's lists (map debug tools spec, 4): a line with its
 * count that opens on a click. Several can be open, and each stays as it
 * was left, in every card, until the app closes. Your zones starts open.
 * Subscribes to whether it's open. */
export function CardFold({ id, name, count, none, children }: CardFoldProps) {
  const open = useShell((s) => s.pages?.cardFolds?.[id]) ?? id === "zones";

  if (count === 0 && none === undefined) return null;

  return (
    <Disclosure
      plain
      lazy
      title={name}
      meta={count}
      open={open}
      onOpenChange={(open) => useShell.setPath(`pages.cardFolds.${id}`, open)}
    >
      <ul className="px-1 pb-1.5 pl-5">
        {count === 0 && <li className="text-ink-faint text-xs">{none}</li>}
        {children}
      </ul>
    </Disclosure>
  );
}
