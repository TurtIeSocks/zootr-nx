import { Search, X } from "lucide-react";
import { type ReactNode, useMemo, useState } from "react";
import type { Outside, OutsideItem, PlandoItem } from "@/bindings";
import { Tip } from "@/components/tip";
import { Button } from "@/components/ui/button";
import { GotArt } from "@/items/got-art";
import { itemLabels } from "@/lib/plando";
import { cn } from "@/lib/utils";

/** Props for {@link ItemDrawer}. */
interface ItemDrawerProps {
  items: PlandoItem[];
  /** What the game has beyond the pool, greyed with why. */
  outside: OutsideItem[];
  /** The item each clicked pin takes, by actor. */
  stamp: string | null;
  onStamp: (actor: string | null) => void;
}

/** Why an item outside the pool can't be pinned, as its tip says. */
const WHY: Record<Outside, string> = {
  started: "You start with it",
  "not-dealt": "No check these settings shuffle holds it",
};

/** Every item the game has, as the Items grid draws it, beside the map:
 * the pool's to pick, then the rest greyed, saying why. The one picked is
 * stamped onto each pin clicked until it's put down. */
export function ItemDrawer({
  items,
  outside,
  stamp,
  onStamp,
}: ItemDrawerProps) {
  const [query, setQuery] = useState("");
  const { pool, rest } = useMemo(() => {
    const q = query.trim().toLowerCase();
    const hit = (i: PlandoItem) => i.name.toLowerCase().includes(q);
    // One tile a name, as the table's picker lists them: the pool names a
    // chest's rupee and a loose one alike.
    const labels = itemLabels(items);
    const seen = new Set(labels.keys());
    const rest = outside.filter(
      (o) => !seen.has(o.item.name) && seen.add(o.item.name) && hit(o.item),
    );
    return { pool: [...labels.values()].filter(hit), rest };
  }, [items, outside, query]);
  const picked = items.find((i) => i.actor === stamp);
  const started = rest.filter((o) => o.why === "started").length;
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
        <Tiles>
          {pool.map((i) => (
            <Tile
              key={i.actor}
              item={i}
              pressed={i.actor === stamp}
              onClick={() => onStamp(i.actor === stamp ? null : i.actor)}
            />
          ))}
        </Tiles>
        {rest.length > 0 && (
          <>
            <p className="mt-4 font-medium text-ink-muted text-xs">
              Outside the pool
            </p>
            <p className="mb-2 text-ink-faint text-xs">
              {started > 0 && `You start with ${started}. `}
              Pin one by taking it out of Inventory or turning on its shuffle
            </p>
            <Tiles>
              {rest.map((o) => (
                <Tile key={o.item.actor} item={o.item} why={WHY[o.why]} />
              ))}
            </Tiles>
          </>
        )}
        {pool.length + rest.length === 0 && (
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

/** A grid of {@link Tile}s. */
function Tiles({ children }: { children: ReactNode }) {
  return <div className="grid grid-cols-5 gap-1.5">{children}</div>;
}

/** Props for {@link Tile}. */
interface TileProps {
  item: PlandoItem;
  pressed?: boolean;
  onClick?: () => void;
  /** Why it can't be picked: greys it, and its tip says so. */
  why?: string;
}

/** One item's art, to pick, or greyed with why it can't be. */
function Tile({ item, pressed, onClick, why }: TileProps) {
  return (
    <Tip tip={why ? `${item.name}: ${why}` : item.name}>
      <button
        type="button"
        aria-label={item.name}
        aria-pressed={why ? undefined : pressed}
        aria-disabled={!!why}
        onClick={why ? undefined : onClick}
        className={cn(
          "flex aspect-square items-center justify-center rounded-md border border-transparent p-1.5 transition-colors duration-(--duration-fast)",
          why
            ? "cursor-default opacity-35 grayscale"
            : "cursor-pointer hover:bg-surface-hover",
          pressed && "border-primary bg-primary/10 hover:bg-primary/15",
        )}
      >
        {item.got ? (
          <GotArt got={item.got} />
        ) : (
          <span className="line-clamp-2 text-[9px] text-ink-muted leading-tight">
            {item.name}
          </span>
        )}
      </button>
    </Tip>
  );
}
