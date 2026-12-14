import type { Update } from "@tauri-apps/plugin-updater";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  within,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { commands } from "@/bindings";
import { install, installable } from "@/features/update/install";
import { SidebarFoot } from "@/shell/sidebar-foot";
import { useConfig } from "@/stores/config";
import { ROUTE, useRoute } from "@/stores/route";
import { useSeeds } from "@/stores/seeds";
import { useUi } from "@/stores/ui";
import { useUpdate } from "@/stores/update";

vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn() }));
vi.mock("@/features/update/install", () => ({
  installable: vi.fn(),
  install: vi.fn(),
}));

const webview = vi.hoisted(() => ({ open: false }));
vi.mock("@tauri-apps/api/webviewWindow", () => ({
  WebviewWindow: {
    getByLabel: async () => (webview.open ? { label: "dev" } : null),
  },
}));

const UPDATE = { version: "0.2.0" } as Update;
const RELEASE = {
  version: "0.2.0",
  url: "https://github.com/o/r/releases/tag/v0.2.0",
  changelog: "https://github.com/o/r/blob/main/CHANGELOG.md",
  notes: "",
  published: "",
  apCompat: null,
};

const target = (name: string, over = {}) => ({
  name,
  app: true,
  mod_dir: true,
  running: false,
  ...over,
});

beforeEach(() => {
  useUpdate.setState({
    latest: null,
    current: "0.1.0",
    commit: "abc1234",
    release: true,
  });
  useSeeds.setPath("status", {
    game: true,
    targets: [target("Emu"), target("Ship"), target("Hardware")],
  });
  useConfig.setPath("config.dev_tools", false);
  vi.mocked(installable).mockResolvedValue(UPDATE);
  vi.mocked(install).mockReturnValue(new Promise(() => {}));
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  webview.open = false;
  vi.clearAllMocks();
  useUi.setPath("update.skipped", null);
  useRoute.setState(ROUTE);
  useSeeds.setPath("running", false);
});

const foot = async () => {
  render(<SidebarFoot />);
  await act(async () => {});
};

const status = () =>
  screen.getByRole("button", {
    name: /Ready to play|missing|No target|problems/,
  });

test("one status row says Ready to play with the target count", async () => {
  await foot();
  expect(status().textContent).toBe("Ready to play3 targets");
  // The five pills are gone.
  expect(screen.queryByText("Game Dump")).toBeNull();
});

test("its popover lists the dump and each target, each opening its page", async () => {
  useSeeds.setPath("status.targets", [
    target("Emu", { running: true }),
    target("Ship"),
  ]);
  await foot();
  fireEvent.click(status());
  const list = within(screen.getByRole("dialog"));
  expect(list.getAllByRole("button").map((b) => b.textContent)).toEqual([
    "Game dump",
    "Emu running",
    "Ship",
  ]);
  fireEvent.click(list.getByRole("button", { name: "Ship" }));
  expect(useRoute.getState()).toMatchObject({
    tab: "Settings",
    section: "targets",
  });
});

test("a missing dump turns the row danger and names it", async () => {
  useSeeds.setPath("status.game", false);
  await foot();
  expect(status().textContent).toBe("Game dump missing3 targets");
  expect(status().className).toContain("text-danger-ink");
});

test("a missing target names it, and several count", async () => {
  useSeeds.setPath("status.targets", [target("Emu", { app: false })]);
  await foot();
  expect(status().textContent).toBe("Emu missing1 target");
  cleanup();
  useSeeds.setPath("status.game", false);
  await foot();
  expect(status().textContent).toBe("2 problems1 target");
});

test("no target says so", async () => {
  useSeeds.setPath("status.targets", []);
  await foot();
  expect(status().textContent).toBe("No target yet0 targets");
});

test("the version is always shown, with the commit in its tooltip", async () => {
  await foot();
  const version = screen.getByText("v0.1.0");
  fireEvent.focus(version);
  expect((await screen.findAllByRole("tooltip"))[0]?.textContent).toBe(
    "v0.1.0 · abc1234",
  );
});

test("the update line sits above the status row, and Restart installs it", async () => {
  useUpdate.setState({ latest: RELEASE });
  await foot();
  const line = screen.getByText(/is ready/).closest("div") as HTMLElement;
  const row = status();
  expect(
    line.compareDocumentPosition(row) & Node.DOCUMENT_POSITION_FOLLOWING,
  ).toBeTruthy();
  expect(line.className).toContain("bg-primary-soft");
  fireEvent.click(within(line).getByRole("button", { name: "Restart" }));
  expect(install).toHaveBeenCalledWith(UPDATE, expect.any(Function));
});

test("without developer tools the foot has no dev panel toggle", async () => {
  await foot();
  expect(screen.queryByRole("button", { name: /Dev panel/ })).toBeNull();
});

test("with developer tools the toggle opens the panel, tinted while it is open", async () => {
  vi.spyOn(commands, "devPopOut").mockResolvedValue({
    status: "ok",
    data: null,
  });
  useConfig.setPath("config.dev_tools", true);
  vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
  await foot();
  const toggle = () => screen.getByRole("button", { name: "Dev panel" });
  expect(toggle().getAttribute("aria-pressed")).toBe("false");
  // The version is on the left, the toggle to its right.
  expect(
    screen.getByText("v0.1.0").compareDocumentPosition(toggle()) &
      Node.DOCUMENT_POSITION_FOLLOWING,
  ).toBeTruthy();
  fireEvent.click(toggle());
  expect(commands.devPopOut).toHaveBeenCalled();
  webview.open = true;
  await act(async () => {
    await vi.advanceTimersByTimeAsync(1000);
  });
  expect(toggle().getAttribute("aria-pressed")).toBe("true");
  expect(toggle().className).toContain("aria-pressed:bg-primary-soft");
});
