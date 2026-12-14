import { cleanup, render, screen } from "@testing-library/react";
import { VirtuosoMockContext } from "react-virtuoso";
import { afterEach, expect, test, vi } from "vitest";
import type { Spoiler } from "@/bindings";
import { seed, spot } from "@/routes/spoiler/fixture";
import { SpoilerSheet } from "@/routes/spoiler/spoiler-sheet";
import { useUi } from "@/stores/ui";

/** A full-shuffle seed's worth of checks. */
const big = (): Spoiler => ({
  ...seed(),
  spots: Array.from({ length: 2000 }, (_, i) =>
    spot(`h${i}`, `Area ${i % 40}`, `Check ${i}`, ["Item_A", "Item"]),
  ),
});

vi.mock("@/bindings", () => ({
  commands: {
    spoiler: async () => ({ status: "ok", data: big() }),
  },
}));

afterEach(() => {
  cleanup();
  useUi.setPath("spoiler.tab", "spheres");
});

test("a 2,000-check spoiler draws only the rows in view", async () => {
  useUi.setPath("spoiler.tab", "checks");
  render(
    <VirtuosoMockContext.Provider
      value={{ viewportHeight: 600, itemHeight: 34 }}
    >
      <SpoilerSheet id={7} />
    </VirtuosoMockContext.Provider>,
  );
  await screen.findByText("2000 of 2000 checks");
  const rows = screen.getAllByRole("row").length;
  expect(rows).toBeGreaterThan(1);
  expect(rows).toBeLessThan(100);
});
