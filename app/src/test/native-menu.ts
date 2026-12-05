import { vi } from "vitest";

/** An item of a menu the code under test built. */
interface Item {
  text?: string;
  item?: string;
  checked?: boolean;
  enabled?: boolean;
  action?: () => void;
  /** A submenu's own items. */
  items?: Item[];
}

/** The items of the menu last shown. */
export let shownItems: Item[] = [];

/** Stands in for `@tauri-apps/api/menu`: `vi.mock("@tauri-apps/api/menu",
 * () => import("@/test/native-menu"))`. */
export const Menu = {
  new: vi.fn(async ({ items }: { items: Item[] }) => ({
    popup: vi.fn(async () => {
      shownItems = items;
    }),
    close: vi.fn(async () => {}),
  })),
};

/** The item called `text` in `items` or a submenu of theirs. */
const find = (items: Item[], text: string): Item | undefined => {
  for (const i of items) {
    const found = i.text === text ? i : i.items && find(i.items, text);
    if (found) return found;
  }
};

/** The shown menu's item called `text`, in it or a submenu. */
export function shownItem(text: string): Item {
  const found = find(shownItems, text);
  if (!found) throw new Error(`no "${text}" in ${JSON.stringify(shownItems)}`);
  return found;
}
