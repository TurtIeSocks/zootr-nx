import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { TrackView } from "@/bindings";
import { full } from "@/lib/config";
import { Audio } from "@/routes/settings/audio/audio";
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

const track: TrackView = {
  id: "kokiri-forest",
  label: "Kokiri Forest",
  pool: "area",
  band: 0,
  band_label: "-",
  ms: 60000,
  looping: true,
  song: true,
  gives_none: null,
  custom: false,
};

vi.mock("@/bindings", () => ({
  commands: { audioCatalog: async () => [track] },
}));

Element.prototype.hasPointerCapture = () => false;
Element.prototype.releasePointerCapture = () => {};
Element.prototype.scrollIntoView = () => {};

afterEach(() => {
  cleanup();
  drawn.headers = 0;
});

test("the catalog loading draws the tracks, not the page's header", async () => {
  useSeeds.setPath("status", { game: true, targets: [] });
  useConfig.setPath("config", full({}));
  render(<Audio />);
  await screen.findByText("Kokiri Forest");
  expect(drawn.headers).toBe(1);
});
