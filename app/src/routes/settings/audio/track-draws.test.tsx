import { cleanup, render, screen } from "@testing-library/react";
import { act } from "react";
import { afterEach, expect, test, vi } from "vitest";
import type { TrackView } from "@/bindings";
import { full } from "@/lib/config";
import { Audio as AudioPane } from "@/routes/settings/audio/audio";
import { useConfig } from "@/stores/config";
import { useSeeds } from "@/stores/seeds";

/** How often each track's mode switch drew, by its label: one per draw of
 * its row. */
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

const track = (id: string, label: string): TrackView => ({
  id,
  label,
  pool: "area",
  band: 0,
  band_label: "-",
  ms: 60000,
  looping: true,
  song: true,
  gives_none: null,
  custom: false,
});

vi.mock("@/bindings", () => ({
  commands: {
    audioCatalog: async () => [
      track("kokiri-forest", "Kokiri Forest"),
      track("market", "Market"),
      track("zora-domain", "Zora's Domain"),
    ],
  },
}));

Element.prototype.hasPointerCapture = () => false;
Element.prototype.releasePointerCapture = () => {};
Element.prototype.scrollIntoView = () => {};

afterEach(cleanup);

const modeOf = (label: string) =>
  `${label}: its pool, vanilla, or a picked song`;

test("picking one track's song draws its row and not the others", async () => {
  useSeeds.setPath("status", { game: true, targets: [] });
  useConfig.setPath("config", full({}));
  render(<AudioPane />);
  await screen.findByText("Kokiri Forest");
  const before = { ...drawn.rows };
  act(() =>
    useConfig.setPath("config.audio", { tracks: { market: "zora-domain" } }),
  );
  const redrawn = (label: string) =>
    (drawn.rows[modeOf(label)] ?? 0) - (before[modeOf(label)] ?? 0);
  expect(redrawn("Market")).toBeGreaterThan(0);
  expect(redrawn("Kokiri Forest")).toBe(0);
  expect(redrawn("Zora's Domain")).toBe(0);
});
