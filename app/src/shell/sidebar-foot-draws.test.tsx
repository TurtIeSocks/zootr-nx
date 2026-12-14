import { act, cleanup, render } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { SidebarFoot } from "@/shell/sidebar-foot";
import { useSeeds } from "@/stores/seeds";

vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn() }));
vi.mock("@tauri-apps/api/webviewWindow", () => ({
  WebviewWindow: { getByLabel: async () => null },
}));

/** How often the status row's own frame drew: its popover is the row's
 * root, so it draws only with the row. */
const drawn = vi.hoisted(() => ({ row: 0 }));
vi.mock("@/components/ui/popover", async (original) => {
  const real = await original<typeof import("@/components/ui/popover")>();
  return {
    ...real,
    Popover: (props: Parameters<typeof real.Popover>[0]) => {
      drawn.row++;
      return real.Popover(props);
    },
  };
});

const target = (name: string, running = false) => ({
  name,
  app: true,
  mod_dir: true,
  running,
});

beforeEach(() => {
  useSeeds.setPath("status", { game: true, targets: [target("Emu")] });
  drawn.row = 0;
});

afterEach(cleanup);

test("the game's status changing draws the status row's button, not its frame", async () => {
  const { getByRole } = render(<SidebarFoot />);
  await act(async () => {});
  const before = drawn.row;
  act(() =>
    useSeeds.setPath("status", {
      game: true,
      targets: [target("Emu", true)],
    }),
  );
  expect(getByRole("button", { name: /Ready to play/ })).toBeTruthy();
  expect(drawn.row - before).toBe(0);
});
