import { openUrl } from "@tauri-apps/plugin-opener";
import type { Update } from "@tauri-apps/plugin-updater";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { AppMenu } from "@/shell/app-menu";
import { useReport } from "@/stores/report";
import { useSeeds } from "@/stores/seeds";
import { useUi } from "@/stores/ui";
import { useUpdate } from "@/stores/update";
import { install, installable } from "@/update/install";

vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn() }));
vi.mock("@/update/install", () => ({ installable: vi.fn(), install: vi.fn() }));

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
  vi.stubEnv("VITE_UPDATE_REPO", "o/r");
  useUpdate.setState({
    latest: null,
    current: "0.1.0",
    commit: "abc1234",
    release: true,
    checked: null,
  });
  vi.mocked(installable).mockResolvedValue(UPDATE);
  vi.mocked(install).mockReturnValue(new Promise(() => {}));
});

afterEach(() => {
  cleanup();
  vi.unstubAllEnvs();
  vi.unstubAllGlobals();
  vi.clearAllMocks();
  useUi.setPath("update.skipped", null);
  useUi.setPath("theme", "system");
  useSeeds.setPath("running", false);
  useReport.setState({ open: false, note: "" });
});

const wordmark = () => screen.getByRole("button", { name: /zootr-nx/ });

/** Opens the menu and lets the updater's check settle. */
async function open() {
  render(<AppMenu />);
  fireEvent.click(wordmark());
  await act(async () => {});
}

const items = () =>
  within(screen.getByRole("dialog"))
    .getAllByRole("button")
    .map((b) => b.textContent);

test("the wordmark is the menu button, with the version and commit in its head", async () => {
  await open();
  expect(screen.getByText("v0.1.0 · abc1234")).toBeTruthy();
  expect(items()).toEqual([
    "What's new",
    "Check for updates",
    "Light",
    "Dark",
    "Auto",
    "Report a bug",
    "Source on GitHub",
  ]);
});

test("an update ready dots the wordmark and puts Restart to update first", async () => {
  useUpdate.setState({ latest: RELEASE });
  render(<AppMenu />);
  expect(
    within(wordmark()).getByRole("img", { name: "Update ready" }),
  ).toBeTruthy();
  fireEvent.click(wordmark());
  await act(async () => {});
  expect(items()[0]).toBe("Restart to update" + "v0.2.0");
  expect(screen.getByText("v0.2.0 ready")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: /Restart to update/ }));
  expect(install).toHaveBeenCalledWith(UPDATE, expect.any(Function));
});

test("no dot and no restart without an update, or for a skipped one", async () => {
  useUpdate.setState({ latest: RELEASE });
  useUi.setPath("update.skipped", "0.2.0");
  await open();
  expect(within(wordmark()).queryByRole("img")).toBeNull();
  expect(
    screen.queryByRole("button", { name: /Restart to update/ }),
  ).toBeNull();
});

test("a running game holds the restart", async () => {
  useUpdate.setState({ latest: RELEASE });
  useSeeds.setPath("running", true);
  render(<AppMenu />);
  fireEvent.click(wordmark());
  await act(async () => {});
  const restart = screen.getByRole("button", { name: /Restart to update/ });
  expect(restart.getAttribute("aria-disabled")).toBe("true");
  fireEvent.click(restart);
  expect(install).not.toHaveBeenCalled();
});

test("Check for updates says when it last checked, then what it found", async () => {
  useUpdate.setState({ checked: Date.now() - 5 * 60_000 });
  vi.stubGlobal(
    "fetch",
    vi.fn().mockResolvedValue({
      ok: true,
      json: async () => ({ tag_name: "v0.1.0", html_url: "https://x/y" }),
    }),
  );
  await open();
  const check = () => screen.getByRole("button", { name: /Check for updates/ });
  expect(check().textContent).toBe("Check for updates5m ago");
  await act(async () => fireEvent.click(check()));
  expect(fetch).toHaveBeenCalledTimes(1);
  expect(check().textContent).toBe("Check for updatesUp to date");
  expect(useUpdate.getState().checked).toBeGreaterThan(Date.now() - 5000);
});

test("Check for updates leaves the time out until one was made", async () => {
  await open();
  expect(
    screen.getByRole("button", { name: /Check for updates/ }).textContent,
  ).toBe("Check for updates");
});

test("What's new opens the changelog", async () => {
  vi.stubGlobal(
    "fetch",
    vi.fn().mockResolvedValue({ ok: true, json: async () => [] }),
  );
  await open();
  fireEvent.click(screen.getByRole("button", { name: "What's new" }));
  expect(
    await screen.findByRole("heading", { name: "Changelog" }),
  ).toBeTruthy();
});

test("Theme picks the theme", async () => {
  await open();
  fireEvent.click(screen.getByRole("button", { name: "Dark" }));
  expect(useUi.getState().theme).toBe("dark");
  fireEvent.click(screen.getByRole("button", { name: "Auto" }));
  expect(useUi.getState().theme).toBe("system");
  expect(
    screen.getByRole("button", { name: "Auto" }).getAttribute("aria-pressed"),
  ).toBe("true");
});

test("Report a bug opens the issue form, not the report dialog", async () => {
  await open();
  fireEvent.click(screen.getByRole("button", { name: "Report a bug" }));
  await waitFor(() => expect(openUrl).toHaveBeenCalled());
  const url = new URL(vi.mocked(openUrl).mock.calls.at(-1)?.[0] ?? "");
  expect(url.searchParams.get("template")).toBe("bug.yml");
  expect(useReport.getState().open).toBe(false);
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("Source on GitHub opens the repo", async () => {
  await open();
  fireEvent.click(screen.getByRole("button", { name: "Source on GitHub" }));
  expect(openUrl).toHaveBeenCalledWith(
    expect.stringMatching(/^https:\/\/github\.com\/.+\/zootr-nx$/),
  );
});
