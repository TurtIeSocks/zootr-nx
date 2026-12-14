import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { PaletteView } from "@/bindings";
import { PreviewPanel } from "@/routes/settings/colors/preview-panel";
import { useUi } from "@/stores/ui";

vi.mock("./model-view", () => ({ ModelView: () => <p>model</p> }));

/** The sources the panel asked images for. */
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

afterEach(cleanup);

test("going to the Model tab and back keeps the two textures, loading none", async () => {
  useUi.setPath("colors.tab", "texture");
  render(
    <PreviewPanel palette={palette} picked={{ hex: "#222222" }} saved={null} />,
  );
  await act(async () => {
    await Promise.resolve();
  });
  expect(screen.getAllByRole("img").length).toBe(2);
  act(() => useUi.setPath("colors.tab", "model"));
  urls.length = 0;
  act(() => useUi.setPath("colors.tab", "texture"));
  expect(screen.getAllByRole("img").length).toBe(2);
  await act(async () => {
    await Promise.resolve();
  });
  expect(urls.length).toBe(0);
});
