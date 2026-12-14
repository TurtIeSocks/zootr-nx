import type { Update } from "@tauri-apps/plugin-updater";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { install, installable } from "@/features/update/install";
import { AppMenu } from "@/shell/app-menu";
import { useUi } from "@/stores/ui";
import { useUpdate } from "@/stores/update";

vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn() }));
vi.mock("@/features/update/install", () => ({
  installable: vi.fn(),
  install: vi.fn(),
}));

/** How often the menu's own frame drew: its popover is the frame's root,
 * so it draws only with the menu. */
const drawn = vi.hoisted(() => ({ frame: 0 }));
vi.mock("@/components/ui/popover", async (original) => {
  const real = await original<typeof import("@/components/ui/popover")>();
  return {
    ...real,
    Popover: (props: Parameters<typeof real.Popover>[0]) => {
      drawn.frame++;
      return real.Popover(props);
    },
  };
});

const UPDATE = { version: "0.2.0" } as Update;
const RELEASE = {
  version: "0.2.0",
  url: "https://github.com/o/r/releases/tag/v0.2.0",
  changelog: "https://github.com/o/r/blob/main/CHANGELOG.md",
  notes: "",
  published: "",
  apCompat: null,
};

beforeEach(() => {
  useUpdate.setState({
    latest: null,
    current: "0.1.0",
    commit: "abc1234",
    release: true,
    checked: null,
    progress: null,
  });
  vi.mocked(installable).mockResolvedValue(UPDATE);
  vi.mocked(install).mockReturnValue(new Promise(() => {}));
  drawn.frame = 0;
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
  useUi.setPath("update.skipped", null);
});

test("an update arriving draws the wordmark's dot, not the menu's frame", async () => {
  render(<AppMenu />);
  await act(async () => {});
  const before = drawn.frame;
  act(() => useUpdate.setState({ latest: RELEASE }));
  expect(screen.getByRole("img", { name: "Update ready" })).toBeTruthy();
  expect(drawn.frame - before).toBe(0);
});

test("an install's progress ticking draws its line, not the menu's frame", async () => {
  useUpdate.setState({ latest: RELEASE });
  render(<AppMenu />);
  fireEvent.click(screen.getByRole("button", { name: /zootr-nx/ }));
  await act(async () => {});
  const before = drawn.frame;
  act(() => useUpdate.setPath("progress", { done: 5, total: 10 }));
  expect(screen.getByText("Installing…")).toBeTruthy();
  expect(drawn.frame - before).toBe(0);
});
