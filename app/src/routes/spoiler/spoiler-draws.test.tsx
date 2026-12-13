import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { seed } from "@/routes/spoiler/fixture";
import { SpoilerSheet } from "@/routes/spoiler/spoiler-sheet";
import { useUi } from "@/stores/ui";

vi.mock("@/bindings", () => ({
  commands: {
    spoiler: async () => ({ status: "ok", data: seed() }),
  },
}));

/** How often the tab picker drew. */
const drawn = vi.hoisted(() => ({ tabs: 0 }));
vi.mock("@/components/ui/segmented", async (original) => {
  const real = await original<typeof import("@/components/ui/segmented")>();
  return {
    Segmented: (props: Parameters<typeof real.Segmented>[0]) => {
      drawn.tabs++;
      return real.Segmented(props);
    },
  };
});

afterEach(cleanup);

test("narrowing Spheres to the Way of the Hero does not draw the tabs again", async () => {
  render(<SpoilerSheet id={7} />);
  await screen.findByRole("checkbox", { name: "Way of the Hero Only" });
  const before = drawn.tabs;
  act(() => useUi.setPath("spoiler.heroOnly", true));
  expect(useUi.getPath("spoiler.heroOnly")).toBe(true);
  expect(drawn.tabs - before).toBe(0);
  act(() => useUi.setPath("spoiler.heroOnly", false));
});
