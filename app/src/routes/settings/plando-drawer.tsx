import { Search, X } from "lucide-react";
import { useEffect, useMemo } from "react";
import type { Outside, OutsideItem, PlandoItem, Section } from "@/bindings";
import { GhostButton } from "@/components/buttons/ghost";
import { Tip } from "@/components/tip";
import { GotArt } from "@/features/tracker";
import { hasAll, words } from "@/lib/matching";
import { itemLabels, itemText, levelsTip } from "@/lib/plando";
import { cn } from "@/lib/utils";
import { useShell } from "@/stores/shell";

/** Props for {@link PlandoDrawer}. */
interface PlandoDrawerProps {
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

/** The drawer's groups in the Items page's order, by their heading:
 * pickups (no section) last. */
const GROUPS: [Section | null, string][] = [
  ["Inventory", "Items"],
  ["Trade", "Trade"],
  ["Masks", "Masks"],
  ["Equipment", "Equipment"],
  ["Upgrades", "Upgrades"],
  ["Quest", "Quest"],
  ["Songs", "Songs"],
  ["Stones", "Spiritual Stones"],
  ["Medallions", "Medallions"],
  ["Souls", "Souls"],
  ["NpcSouls", "NPC Souls"],
  ["EnemySouls", "Enemy Souls"],
  ["DogSouls", "Dog Souls"],
  ["DoorKeys", "Door Keys"],
  ["Dungeons", "Dungeon items"],
  [null, "Rupees, ammo and refills"],
];

/** One row: an item, and why it can't be pinned if it can't. */
interface Row {
  item: PlandoItem;
  why?: string;
}

/** Every item the game has, as the Items page orders it, beside the map:
 * each group's pool items to pick, then the rest greyed, saying why. The
 * one picked is stamped onto each pin clicked until it's put down. */
export function PlandoDrawer({
  items,
  outside,
  stamp,
  onStamp,
}: PlandoDrawerProps) {
  const picked = items.find((i) => i.actor === stamp);
  const started = new Set(
    outside.filter((o) => o.why === "started").map((o) => o.item.name),
  ).size;

  // The search starts empty each time the drawer is drawn.
  useEffect(
    () => () => useShell.setPath("settings.plando.query", undefined),
    [],
  );

  return (
    <aside
      aria-label="Items"
      className="flex w-80 shrink-0 flex-col border-line border-l bg-surface"
    >
      <SearchItems />
      <div className="flex-1 overflow-y-auto pb-2">
        {outside.length > 0 && (
          <p className="px-3 pt-2 text-ink-faint text-xs">
            {started > 0 && `You start with ${started}. `}
            Greyed items aren't in the pool: take one out of Inventory or turn
            on its shuffle to pin it
          </p>
        )}
        <DrawerGroups
          items={items}
          outside={outside}
          stamp={stamp}
          onStamp={onStamp}
        />
      </div>
      <div className="flex min-h-11 items-center gap-2 border-line border-t px-3 py-2 text-[13px]">
        {picked ? (
          <>
            <span className="min-w-0 flex-1 truncate">
              Pinning <span className="font-medium">{picked.name}</span>
            </span>
            <GhostButton
              aria-label="Put the item down"
              onClick={() => onStamp(null)}
            >
              <X className="size-4" />
              Esc
            </GhostButton>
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

/** The drawer's search field. */
function SearchItems() {
  return (
    <label
      htmlFor="plando-search"
      className="flex items-center gap-2 border-line border-b px-3 py-2"
    >
      <Search className="size-4 shrink-0 text-ink-faint" />
      <QueryInput />
    </label>
  );
}

/** The input the search is typed in. Subscribes to the search. */
function QueryInput() {
  const query = useShell((s) => s.settings?.plando?.query ?? "");

  return (
    <input
      id="plando-search"
      type="search"
      aria-label="Search items"
      placeholder="Search items"
      value={query}
      onChange={(e) =>
        useShell.setPath("settings.plando.query", e.target.value)
      }
      className="min-w-0 flex-1 bg-transparent text-[13px] outline-none placeholder:text-ink-faint"
    />
  );
}

/** The drawer's groups of items the search matches, or that none does.
 * Subscribes to the search. */
function DrawerGroups({
  items,
  outside,
  stamp,
  onStamp,
}: Pick<PlandoDrawerProps, "items" | "outside" | "stamp" | "onStamp">) {
  const query = useShell((s) => s.settings?.plando?.query ?? "");

  const groups = useMemo(() => {
    const ws = words(query);
    const pool = itemLabels(items);
    const rest = itemLabels(outside.map((o) => o.item));
    const why = new Map(outside.map((o) => [o.item.actor, WHY[o.why]]));
    const rows: Row[] = [
      ...pool.values(),
      ...[...rest].filter(([name]) => !pool.has(name)).map(([, i]) => i),
    ]
      .filter((i) => hasAll(itemText(i), ws))
      .map((item) => ({ item, why: why.get(item.actor) }));
    return GROUPS.map(([section, heading]) => ({
      heading,
      rows: rows.filter((r) => r.item.section === section),
    })).filter((g) => g.rows.length > 0);
  }, [items, outside, query]);

  return (
    <>
      {groups.map((g) => (
        <section key={g.heading} aria-label={g.heading}>
          <h3 className="sticky top-0 z-10 bg-surface px-3 pt-3 pb-1 font-medium text-ink-muted text-xs">
            {g.heading}
          </h3>
          <ul className="px-1.5">
            {g.rows.map(({ item, why }) => (
              <li key={item.actor}>
                <ItemRow
                  item={item}
                  why={why}
                  pressed={item.actor === stamp}
                  onClick={() =>
                    onStamp(item.actor === stamp ? null : item.actor)
                  }
                />
              </li>
            ))}
          </ul>
        </section>
      ))}
      {groups.length === 0 && (
        <p className="px-3 pt-3 text-ink-muted text-xs">No item matches</p>
      )}
    </>
  );
}

/** Props for {@link ItemRow}. */
interface ItemRowProps {
  item: PlandoItem;
  pressed: boolean;
  onClick: () => void;
  /** Why it can't be picked: greys it, and its tip says so. */
  why?: string;
}

/** One item, its art and name, to pick, or greyed with why it can't be. */
function ItemRow({ item, pressed, onClick, why }: ItemRowProps) {
  const row = (
    <button
      type="button"
      aria-label={item.name}
      aria-pressed={why ? undefined : pressed}
      aria-disabled={!!why}
      onClick={why ? undefined : onClick}
      className={cn(
        "flex w-full items-center gap-2.5 rounded-md border border-transparent px-1.5 py-1 text-left text-[13px] transition-colors duration-(--duration-fast)",
        why
          ? "cursor-default text-ink-faint"
          : "cursor-pointer hover:bg-surface-hover",
        pressed && "border-primary bg-primary/10 hover:bg-primary/15",
      )}
    >
      <span
        className={cn(
          "flex size-6 shrink-0 items-center justify-center",
          why && "opacity-40 grayscale",
        )}
      >
        {item.got && <GotArt got={item.got} />}
      </span>
      <span className="line-clamp-2 min-w-0 flex-1 leading-tight">
        {item.name}
      </span>
    </button>
  );
  const tip = [levelsTip(item), why].filter(Boolean).join(". ");

  return tip ? <Tip tip={tip}>{row}</Tip> : row;
}
