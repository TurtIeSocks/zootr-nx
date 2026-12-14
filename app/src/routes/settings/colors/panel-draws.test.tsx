import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { PaletteView } from "@/bindings";
import { PreviewPanel } from "@/routes/settings/colors/preview-panel";
import { useUi } from "@/stores/ui";

/** How often the panel's card drew: it draws with the panel's own
 * component, which the tab changing must leave alone. */
const drawn = vi.hoisted(() => ({ cards: 0 }));
vi.mock("@/components/card", async (original) => {
  const real = await original<typeof import("@/components/card")>();
  return {
    ...real,
    Card: (props: React.ComponentProps<typeof real.Card>) => {
      drawn.cards++;
      return real.Card(props);
    },
  };
});

vi.mock("./model-view", () => ({ ModelView: () => <p>model</p> }));

class FakeImage {
  onload: (() => void) | null = null;
  onerror: (() => void) | null = null;
  set src(_: string) {
    queueMicrotask(() => this.onload?.());
  }
}
vi.stubGlobal("Image", FakeImage);

const palette: PaletteView = {
  id: "hair",
  label: "Hair",
  group: "link",
  vanilla: ["#111111"],
  names: [],
  unpainted: [],
  sheets: 1,
  views: ["Front"],
  problem: null,
};

afterEach(() => {
  cleanup();
  drawn.cards = 0;
});

test("the tab changing draws the panel's body, not the panel", async () => {
  useUi.setPath("colors.tab", "texture");
  render(
    <PreviewPanel palette={palette} picked={{ hex: "#222222" }} saved={null} />,
  );
  await act(async () => {
    await Promise.resolve();
  });
  drawn.cards = 0;
  act(() => useUi.setPath("colors.tab", "model"));
  expect(screen.getByText("model")).toBeTruthy();
  expect(drawn.cards).toBe(0);
});
