import { act, cleanup, render } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { PopOut } from "@/features/window-frame/pop-out";
import { POP, useUi } from "@/stores/ui";

vi.mock("@/bindings", () => ({
  FLOAT_BAR: 28,
  commands: {},
  events: {},
}));
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({ label: "map" }),
}));
vi.mock("@/features/window-frame/use-window-frame", async (original) => ({
  ...(await original<
    typeof import("@/features/window-frame/use-window-frame")
  >()),
  useWindowFrame: () => null,
}));

/** How often the bar drew: it draws with the pop out's own component, which
 * collapsing must leave alone. */
const drawn = vi.hoisted(() => ({ bars: 0 }));
vi.mock("@/features/window-frame/float-bar", async (original) => {
  const real =
    await original<typeof import("@/features/window-frame/float-bar")>();
  return {
    ...real,
    FloatBar: (props: Parameters<typeof real.FloatBar>[0]) => {
      drawn.bars++;
      return real.FloatBar(props);
    },
  };
});

afterEach(cleanup);

test("collapsing a floating pop out draws its frame and bar no more", () => {
  useUi.setState({ pop: { ...POP, mode: "floating", collapsed: false } });
  render(
    <PopOut title="Map">
      <p>The map</p>
    </PopOut>,
  );
  const before = drawn.bars;
  // The counter sees a draw at all.
  expect(before).toBeGreaterThan(0);
  act(() => useUi.setPath("pop.collapsed", true));
  expect(drawn.bars).toBe(before);
});
