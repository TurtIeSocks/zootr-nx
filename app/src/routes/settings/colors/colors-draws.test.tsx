import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { PaletteView } from "@/bindings";
import { full } from "@/lib/config";
import { Colors } from "@/routes/settings/colors/colors";
import { useConfig } from "@/stores/config";
import { useSeeds } from "@/stores/seeds";

/** How often the page's header drew: it draws with the page's own
 * component, which the catalog loading must leave alone. */
const drawn = vi.hoisted(() => ({ headers: 0 }));
vi.mock("@/components/page-header", async (original) => {
  const real = await original<typeof import("@/components/page-header")>();
  return {
    ...real,
    PageHeader: (props: React.ComponentProps<typeof real.PageHeader>) => {
      drawn.headers++;
      return real.PageHeader(props);
    },
  };
});

const palette: PaletteView = {
  id: "kokiri-tunic",
  label: "Kokiri Tunic",
  group: "link",
  vanilla: ["#40522b"],
  names: [],
  unpainted: [],
  sheets: 1,
  views: [],
  problem: null,
};

vi.mock("@/bindings", () => ({
  commands: {
    colorsCatalog: async () => ({ status: "ok", data: [palette] }),
  },
}));

Element.prototype.hasPointerCapture = () => false;
Element.prototype.releasePointerCapture = () => {};
Element.prototype.scrollIntoView = () => {};

afterEach(() => {
  cleanup();
  drawn.headers = 0;
});

test("the catalog loading draws the palettes, not the page's header", async () => {
  useSeeds.setPath("status", { game: true, targets: [] });
  useConfig.setPath("config", full({}));
  render(<Colors />);
  await screen.findByText("Kokiri Tunic");
  expect(drawn.headers).toBe(1);
});
