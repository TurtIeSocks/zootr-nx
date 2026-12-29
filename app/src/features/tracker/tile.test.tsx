import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { Cell } from "@/bindings";
import { Tile } from "@/features/tracker/tile";

vi.mock("@/bindings", () => ({
  events: {},
  commands: {
    itemsIcons: () => Promise.resolve({ status: "ok", data: null }),
  },
}));

const cell = (patch: Partial<Cell>): Cell => ({
  section: "Inventory",
  label: "Item A",
  icon: "Item_A",
  glyph: "unknown",
  tier: 1,
  tiers: 2,
  count: null,
  row: null,
  hidden: false,
  ...patch,
});

/** How many of the tile's pips are gold, of how many. */
function pips(patch: Partial<Cell>) {
  render(<Tile cell={cell(patch)} size={40} ink="#fff" />);
  const all = [...screen.getByRole("img").querySelectorAll("i")];
  return [
    all.filter((i) => i.classList.contains("bg-gold")).length,
    all.length,
  ];
}

afterEach(cleanup);

test.each([
  ["the Giant's Knife", { section: "Equipment", tier: 1 }, [1, 2]],
  ["the Biggoron's Sword", { section: "Equipment", tier: 2 }, [2, 2]],
  ["the Hookshot", { tier: 1 }, [1, 2]],
  ["the Longshot", { tier: 2 }, [2, 2]],
  ["a missing item", { tier: 0 }, [0, 0]],
  ["an item with one tier", { tiers: 1 }, [0, 0]],
  ["ammo, whose bag has a cell", { tiers: 3, count: 20 }, [0, 0]],
  ["an egg, held or hatched", { section: "Trade" }, [0, 0]],
] satisfies [string, Partial<Cell>, number[]][])(
  "%s shows its pips",
  (_, patch, want) => {
    expect(pips(patch)).toEqual(want);
  },
);
