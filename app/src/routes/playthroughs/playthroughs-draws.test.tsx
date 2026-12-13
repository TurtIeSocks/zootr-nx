import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { Playthroughs } from "@/routes/playthroughs/playthroughs";
import { useConfig } from "@/stores/config";
import { useRuns } from "@/stores/runs";
import { runRow } from "@/test/fixtures";

beforeEach(() => mockIPC(() => {}));
afterEach(() => {
  cleanup();
  clearMocks();
});

/** How often the page's frame drew: the runs change under it, and it
 * should stay still. */
const drawn = vi.hoisted(() => ({ frames: 0 }));
vi.mock("@/components/page-header", async (original) => {
  const real = await original<typeof import("@/components/page-header")>();
  return {
    ...real,
    Page: (props: React.ComponentProps<typeof real.Page>) => {
      drawn.frames++;
      return real.Page(props);
    },
  };
});

const named = (name: string) =>
  runRow({ id: name, name, target: "Emu" }, { state: "ready" });

test("a change to the runs does not draw the page's frame again", () => {
  useConfig.setPath("config.game", "/oot.nup");
  useConfig.setPath("config.targets", [
    { name: "Emu", app: "/a", mod_dir: "/m" },
  ]);
  useRuns.setState({ rows: [named("First")], loaded: true });
  render(<Playthroughs />);
  expect(screen.getByText("First")).toBeTruthy();
  const before = drawn.frames;
  act(() => useRuns.setState({ rows: [named("First"), named("Second")] }));
  expect(screen.getByText("Second")).toBeTruthy();
  expect(drawn.frames - before).toBe(0);
});
