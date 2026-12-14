import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { seed } from "@/routes/spoiler/fixture";
import { SpoilerSheet } from "@/routes/spoiler/spoiler-sheet";
import { useUi } from "@/stores/ui";
import { virtual } from "@/test/virtual";

vi.mock("@/bindings", () => ({
  commands: {
    spoiler: async () => ({ status: "ok", data: seed() }),
  },
}));

/** Counts the searches that run, answering as the real one does. */
const searched = vi.hoisted(() => ({ ran: 0 }));
vi.mock("@/lib/spoiler/rows", async (original) => {
  const real = await original<typeof import("@/lib/spoiler/rows")>();
  return {
    ...real,
    search: (...args: Parameters<typeof real.search>) => {
      searched.ran++;
      return real.search(...args);
    },
  };
});

afterEach(() => {
  cleanup();
  useUi.setPath("spoiler.tab", "spheres");
  useUi.setPath("spoiler.query", "");
});

test("a change of the query runs the search once, for the count and the table", async () => {
  useUi.setPath("spoiler.tab", "checks");
  render(<SpoilerSheet id={7} />, virtual);
  await screen.findByLabelText("Search areas and items");
  const before = searched.ran;
  act(() => useUi.setPath("spoiler.query", "stump"));
  expect(searched.ran - before).toBe(1);
});
