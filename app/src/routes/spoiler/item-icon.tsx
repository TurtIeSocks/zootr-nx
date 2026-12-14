import { iconUrl } from "@/features/tracker";
import { useItems } from "@/stores/items";

/** Props for {@link ItemIcon}. */
interface ItemIconProps {
  /** The item's actor name. */
  item: string;
}

/** The item's icon from the tracker's set, once the dump's are built.
 * Items it has none for show none. */
export function ItemIcon({ item }: ItemIconProps) {
  const game = useItems((s) => s.art === "game");

  if (!game) return null;

  return (
    <img
      src={iconUrl(item)}
      alt=""
      className="size-5 shrink-0 object-contain"
      onError={(e) => {
        e.currentTarget.hidden = true;
      }}
    />
  );
}
