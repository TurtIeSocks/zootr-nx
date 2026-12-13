import { cleanup, render, screen } from "@testing-library/react";
import { act } from "react";
import { afterEach, expect, test, vi } from "vitest";
import type { PaletteView } from "@/bindings";
import { full } from "@/lib/config";
import { Colors as ColorsPane } from "@/routes/settings/colors/colors";
import { useConfig } from "@/stores/config";
import { useSeeds } from "@/stores/seeds";

/** How often each palette's mode switch drew, by its label: one per draw
 * of its row. */
const drawn = vi.hoisted(() => ({ rows: {} as Record<string, number> }));
vi.mock("@/components/ui/segmented", async (original) => {
  const real = await original<typeof import("@/components/ui/segmented")>();
  return {
    ...real,
    Segmented: (props: Parameters<typeof real.Segmented>[0]) => {
      const label = props["aria-label"] ?? "";
      drawn.rows[label] = (drawn.rows[label] ?? 0) + 1;
      return real.Segmented(props);
    },
  };
});

const palette = (id: string, label: string): PaletteView => ({
  id,
  label,
  group: "link",
  vanilla: ["#40522b"],
  names: [],
  unpainted: [],
  sheets: 1,
  views: [],
  problem: null,
});

vi.mock("@/bindings", () => ({
  commands: {
    colorsCatalog: async () => ({
      status: "ok",
      data: [
        palette("kokiri-tunic", "Kokiri Tunic"),
        palette("leather", "Leather"),
        palette("hair", "Hair"),
      ],
    }),
  },
}));

Element.prototype.hasPointerCapture = () => false;
Element.prototype.releasePointerCapture = () => {};
Element.prototype.scrollIntoView = () => {};

afterEach(cleanup);

const modeOf = (label: string) => `${label}: vanilla, random or a color`;

test("picking one palette draws its row and not the others", async () => {
  useSeeds.setPath("status", { game: true, targets: [] });
  useConfig.setPath("config", full({}));
  render(<ColorsPane />);
  await screen.findByText("Kokiri Tunic");
  const before = { ...drawn.rows };
  act(() =>
    useConfig.setPath("config.colors", { "kokiri-tunic": { hex: "#112233" } }),
  );
  const redrawn = (label: string) =>
    (drawn.rows[modeOf(label)] ?? 0) - (before[modeOf(label)] ?? 0);
  expect(redrawn("Kokiri Tunic")).toBeGreaterThan(0);
  expect(redrawn("Leather")).toBe(0);
  expect(redrawn("Hair")).toBe(0);
});
