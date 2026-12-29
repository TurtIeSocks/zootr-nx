import type { Cell, Section } from "@/bindings";
import { Tip } from "@/components/tip";
import { ItemIcon } from "@/features/tracker/item-icon";
import { BADGE } from "@/lib/items/layout";
import { cn } from "@/lib/utils";

/** The sections whose progressive items show their tier as pips. Not Trade,
 * where an egg's cell holds the egg or what hatched, never both. */
const PIPPED: Section[] = ["Upgrades", "Quest", "Equipment", "Inventory"];

/** Props for {@link Tile}. */
export interface TileProps {
  cell: Cell;
  /** Its side in pixels. */
  size: number;
  /** Ink for zootr-nx's own icons, against what's behind the tile. */
  ink: string;
  /** Leaves the count off, for a grid that draws its own. */
  noCount?: boolean;
  /** A color laid over a missing item's opaque icon, so nothing behind
   * the tile shows through it. Without one, a missing item fades. */
  veil?: string;
  className?: string;
  onAnimationEnd?: () => void;
}

/** One item's {@link ItemIcon}, grey while missing, and fainter still
 * where a dungeon has none. A progressive item shows its tier as gold pips
 * where its section calls for them. */
export function Tile({
  cell,
  size,
  ink,
  noCount,
  veil,
  className,
  onAnimationEnd,
}: TileProps) {
  const absent = cell.tiers === 0;
  const missing = cell.tier === 0;
  // A dungeon without the item is veiled twice, as it was faded further.
  const veiled =
    veil !== undefined && missing
      ? { color: veil, layers: absent ? 2 : 1 }
      : undefined;
  // Ammo's tiers are its bag's, which has a cell of its own.
  const pipped =
    PIPPED.includes(cell.section) &&
    cell.count === null &&
    cell.tiers > 1 &&
    !missing;

  return (
    <Tip tip={cell.label}>
      <div
        role="img"
        aria-label={
          absent
            ? `${cell.label} (not in this dungeon)`
            : missing
              ? `${cell.label} (missing)`
              : cell.label
        }
        className={cn(
          "relative flex items-center justify-center transition-[opacity,filter] duration-(--duration-base)",
          !veil &&
            (absent
              ? "opacity-12 grayscale"
              : missing && "opacity-28 grayscale"),
          className,
        )}
        style={{ width: size, height: size }}
        onAnimationEnd={onAnimationEnd}
      >
        <ItemIcon icon={cell.icon} glyph={cell.glyph} ink={ink} veil={veiled} />
        {!noCount && cell.count !== null && !missing && (
          <span className={BADGE}>{cell.count}</span>
        )}
        {pipped && (
          <span className="absolute -bottom-0.75 left-1/2 flex -translate-x-1/2 gap-0.5">
            {Array.from({ length: cell.tiers }, (_, i) => (
              <i
                // biome-ignore lint/suspicious/noArrayIndexKey: pips are only positions
                key={i}
                className={cn(
                  "size-1 rounded-full",
                  i < cell.tier ? "bg-gold" : "bg-line-strong",
                )}
              />
            ))}
            <span className="sr-only">{cell.tier}</span>
          </span>
        )}
      </div>
    </Tip>
  );
}
