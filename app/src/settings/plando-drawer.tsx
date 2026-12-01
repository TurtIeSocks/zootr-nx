import { Search, X } from "lucide-react";
import { useMemo, useState } from "react";
import type { PlandoItem } from "@/bindings";
import { Tip } from "@/components/tip";
import { Button } from "@/components/ui/button";
import { GotArt } from "@/items/got-art";
import { itemLabels } from "@/lib/plando";
import { cn } from "@/lib/utils";

/** Props for {@link ItemDrawer}. */
interface ItemDrawerProps {
  items: PlandoItem[];
  /** The item each clicked pin takes, by actor. */
  stamp: string | null;
  onStamp: (actor: string | null) => void;
}

/** Every item the pool holds, as the Items grid draws it, beside the map.
 * The one picked is stamped onto each pin clicked until it's put down. */
export function ItemDrawer({ items, stamp, onStamp }: ItemDrawerProps) {
  const [query, setQuery] = useState("");
  const shown = useMemo(() => {
    const q = query.trim().toLowerCase();
    // One tile a name, as the table's picker lists them: the pool names a
    // chest's rupee and a loose one alike.
    return [...itemLabels(items).values()].filter((i) =>
      i.name.toLowerCase().includes(q),
    );
  }, [items, query]);
  const drawn = shown.filter((i) => i.got);
  const plain = shown.filter((i) => !i.got);
  const picked = items.find((i) => i.actor === stamp);
  const toggle = (actor: string) => onStamp(actor === stamp ? null : actor);
  return (
    <aside
      aria-label="Items"
      className="flex w-72 shrink-0 flex-col border-line border-l bg-surface"
    >
      <label className="flex items-center gap-2 border-line border-b px-3 py-2">
        <Search className="size-4 shrink-0 text-ink-faint" />
        <input
          type="search"
          aria-label="Search items"
          placeholder="Search items"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          className="min-w-0 flex-1 bg-transparent text-[13px] outline-none placeholder:text-ink-faint"
        />
      </label>
      <div className="flex-1 overflow-y-auto p-3">
        <div className="grid grid-cols-5 gap-1.5">
          {drawn.map((i) => (
            <Tip key={i.actor} tip={i.name}>
              <button
                type="button"
                aria-label={i.name}
                aria-pressed={i.actor === stamp}
                onClick={() => toggle(i.actor)}
                className={cn(
                  "flex aspect-square cursor-pointer items-center justify-center rounded-md border border-transparent p-1.5 transition-colors duration-(--duration-fast) hover:bg-surface-hover",
                  i.actor === stamp &&
                    "border-primary bg-primary/10 hover:bg-primary/15",
                )}
              >
                {i.got && <GotArt got={i.got} />}
              </button>
            </Tip>
          ))}
        </div>
        {plain.length > 0 && (
          <>
            <p className="mt-4 mb-1 font-medium text-ink-muted text-xs">
              Other
            </p>
            <ul className="flex flex-col">
              {plain.map((i) => (
                <li key={i.actor}>
                  <button
                    type="button"
                    aria-pressed={i.actor === stamp}
                    onClick={() => toggle(i.actor)}
                    className={cn(
                      "w-full cursor-pointer rounded-md px-2 py-1 text-left text-[13px] transition-colors duration-(--duration-fast) hover:bg-surface-hover",
                      i.actor === stamp && "bg-primary/10 text-primary-ink",
                    )}
                  >
                    {i.name}
                  </button>
                </li>
              ))}
            </ul>
          </>
        )}
        {shown.length === 0 && (
          <p className="text-ink-muted text-xs">No item matches</p>
        )}
      </div>
      <div className="flex min-h-11 items-center gap-2 border-line border-t px-3 py-2 text-[13px]">
        {picked ? (
          <>
            <span className="min-w-0 flex-1 truncate">
              Pinning <span className="font-medium">{picked.name}</span>
            </span>
            <Button
              variant="ghost"
              size="sm"
              aria-label="Put the item down"
              onClick={() => onStamp(null)}
            >
              <X className="size-4" />
              Esc
            </Button>
          </>
        ) : (
          <span className="text-ink-muted">
            Pick an item, then click pins to place it
          </span>
        )}
      </div>
    </aside>
  );
}
