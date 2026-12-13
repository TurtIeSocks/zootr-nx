import { act, cleanup, render } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { PaletteView, Picked } from "@/bindings";
import { HudPreview } from "@/routes/settings/colors/hud-preview";

vi.mock("@/bindings", () => ({
  commands: { colorsFollow: async () => ["#ffffff"] },
}));
vi.mock("@/lib/api", () => ({
  call: async (p: unknown) => p,
  message: String,
}));

/** The sources the page asked images for. */
const urls: string[] = [];
class FakeImage {
  onload: (() => void) | null = null;
  onerror: (() => void) | null = null;
  set src(v: string) {
    urls.push(v);
    queueMicrotask(() => this.onload?.());
  }
}
vi.stubGlobal("Image", FakeImage);

const palette = (id: string): PaletteView => ({
  id,
  label: id,
  group: "hud",
  vanilla: ["#40522b"],
  names: [],
  unpainted: [],
  sheets: 1,
  views: [],
  problem: null,
});
const PALETTES = [
  "hearts",
  "magic-meter",
  "rupee-icon",
  "pause-backdrop",
  "ui-text",
  "navi-prompt",
].map(palette);

afterEach(cleanup);

const picking = (hex: string) => (): Picked => ({ hex });

test("the HUD asks for each of its five sheets once, on mount and on a color change", async () => {
  const settle = () =>
    act(async () => {
      await Promise.resolve();
    });
  const { rerender } = render(
    <HudPreview palettes={PALETTES} picked={picking("#111111")} />,
  );
  await settle();
  expect(urls.length).toBe(5);
  urls.length = 0;
  rerender(<HudPreview palettes={PALETTES} picked={picking("#222222")} />);
  await settle();
  expect(urls.length).toBe(5);
});
