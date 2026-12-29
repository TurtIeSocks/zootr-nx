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

const sword = (tier: number): Cell => ({
  section: "Equipment",
  label: "Biggoron's Sword",
  icon: "Item_A",
  glyph: "sword",
  tier,
  tiers: 2,
  count: null,
  row: null,
  hidden: false,
});

/** How many of the tile's pips are gold, of how many. */
function pips(tier: number) {
  render(<Tile cell={sword(tier)} size={40} ink="#fff" />);
  const all = [...screen.getByRole("img").querySelectorAll("i")];
  return [
    all.filter((i) => i.classList.contains("bg-gold")).length,
    all.length,
  ];
}

afterEach(cleanup);

test.each([
  [1, [1, 2]],
  [2, [2, 2]],
  [0, [0, 0]],
])("the Biggoron's Sword at tier %i shows its pips", (tier, want) => {
  expect(pips(tier)).toEqual(want);
});
