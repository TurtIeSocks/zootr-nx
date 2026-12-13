import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { save } from "@tauri-apps/plugin-dialog";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { commands, type RunRow } from "@/bindings";
import { ShareSplit } from "@/routes/play/share-split";
import { ROUTE, useRoute } from "@/stores/route";
import { useUi } from "@/stores/ui";
import { runRow, summary } from "@/test/fixtures";
import { toasted } from "@/test/toasts";

vi.mock("@tauri-apps/plugin-dialog", () => ({ save: vi.fn() }));
vi.mock("@tauri-apps/api/path", () => ({
  downloadDir: () => Promise.resolve("/dl"),
  join: (...parts: string[]) => Promise.resolve(parts.join("/")),
}));

const writeText = vi.fn((_: string) => Promise.resolve());

beforeEach(() => {
  mockIPC(() => {});
  Object.assign(navigator, { clipboard: { writeText } });
  useUi.setPath("share.lead", "string");
  useRoute.setState({ ...ROUTE, tab: "Play", run: "fake-run" });
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  vi.mocked(save).mockReset();
  writeText.mockClear();
  clearMocks();
});

/** A run in `state`, with seed 4 built once it has one. */
const run = (state: RunRow["state"]): RunRow =>
  runRow(
    { seed: state === "new" ? null : "4" },
    {
      state,
      seed:
        state === "new"
          ? null
          : summary({ id: 4, seed: "123456", share: "ZR2-WHOLE" }),
    },
  );

/** Opens the chevron's menu and gives its item names. */
async function options() {
  fireEvent.keyDown(
    screen.getByRole("button", { name: "More ways to share" }),
    {
      key: "Enter",
    },
  );
  return screen.findAllByRole("menuitem");
}

/** Picks `name` from the menu. */
async function pick(name: string) {
  await options();
  fireEvent.click(
    await screen.findByRole("menuitem", { name: new RegExp(name) }),
  );
}

test("it leads with the share string, and lists every way to share", async () => {
  render(<ShareSplit row={run("started")} />);
  expect(screen.getByRole("button", { name: "Share string" })).toBeTruthy();
  const items = (await options()).map(
    (i) => i.querySelector("span > span")?.textContent,
  );
  expect(items).toEqual([
    "Share string",
    "Seed",
    "Settings",
    "Everything",
    "Mod",
    "Save",
    "Spoiler",
  ]);
});

test("the lead copies the share string", async () => {
  render(<ShareSplit row={run("ready")} />);
  fireEvent.click(screen.getByRole("button", { name: "Share string" }));
  await waitFor(() => expect(writeText).toHaveBeenCalledWith("ZR2-WHOLE"));
});

test("Seed copies the number, and then leads", async () => {
  render(<ShareSplit row={run("ready")} />);
  await pick("^Seed");
  await waitFor(() => expect(writeText).toHaveBeenCalledWith("123456"));
  expect(await screen.findByRole("button", { name: "Seed" })).toBeTruthy();
  expect(useUi.getState().share.lead).toBe("seed");
});

test("Settings copies the share string without its seed", async () => {
  const bare = vi
    .spyOn(commands, "shareWithoutSeed")
    .mockResolvedValue({ status: "ok", data: "ZRS-BARE" });
  render(<ShareSplit row={run("ready")} />);
  await pick("^Settings");
  await waitFor(() => expect(writeText).toHaveBeenCalledWith("ZRS-BARE"));
  expect(bare).toHaveBeenCalledWith("ZR2-WHOLE");
});

test("Everything saves the report zip about the run", async () => {
  vi.mocked(save).mockResolvedValue("/dl/report.zip");
  vi.spyOn(commands, "reportName").mockResolvedValue("report.zip");
  const report = vi
    .spyOn(commands, "reportSave")
    .mockResolvedValue({ status: "ok", data: null });
  render(<ShareSplit row={run("started")} />);
  await pick("^Everything");
  await waitFor(() =>
    expect(report).toHaveBeenCalledWith(
      "/dl/report.zip",
      expect.any(String),
      "",
      "fake-run",
    ),
  );
});

test.each([
  ["Mod", "Mod", "mod.zip"],
  ["Save", "Save", "save.zip"],
  ["Spoiler", "Spoiler", "spoiler.txt"],
] as const)(
  "%s saves a file of the run where asked",
  async (item, what, file) => {
    vi.mocked(save).mockResolvedValue(`/dl/${file}`);
    vi.spyOn(commands, "exportName").mockResolvedValue({
      status: "ok",
      data: file,
    });
    const out = vi
      .spyOn(commands, "exportSave")
      .mockResolvedValue({ status: "ok", data: null });
    render(<ShareSplit row={run("started")} />);
    await pick(`^${item}`);
    await waitFor(() =>
      expect(out).toHaveBeenCalledWith("fake-run", what, `/dl/${file}`),
    );
    expect(vi.mocked(save).mock.calls[0]?.[0]?.defaultPath).toBe(`/dl/${file}`);
  },
);

test("a cancelled save dialog saves nothing", async () => {
  vi.mocked(save).mockResolvedValue(null);
  vi.spyOn(commands, "exportName").mockResolvedValue({
    status: "ok",
    data: "mod.zip",
  });
  const out = vi.spyOn(commands, "exportSave");
  render(<ShareSplit row={run("started")} />);
  await pick("^Mod");
  await waitFor(() => expect(save).toHaveBeenCalled());
  expect(out).not.toHaveBeenCalled();
});

test("a save that fails says why in a toast", async () => {
  vi.mocked(save).mockResolvedValue("/dl/mod.zip");
  vi.spyOn(commands, "exportName").mockResolvedValue({
    status: "ok",
    data: "mod.zip",
  });
  vi.spyOn(commands, "exportSave").mockResolvedValue({
    status: "error",
    error: "FakeRun's seed isn't installed",
  });
  render(<ShareSplit row={run("started")} />);
  await pick("^Mod");
  expect(await toasted("isn't installed")).toBeTruthy();
});

test("with no seed only Everything can be shared, and a run not played has no save", async () => {
  render(<ShareSplit row={run("new")} />);
  const disabled = (await options()).map(
    (i) =>
      i.getAttribute("aria-disabled") === "true" ||
      i.hasAttribute("data-disabled"),
  );
  expect(disabled).toEqual([true, true, true, false, true, true, true]);
  cleanup();
  render(<ShareSplit row={run("ready")} />);
  const ready = (await options()).map((i) => i.hasAttribute("data-disabled"));
  expect(ready).toEqual([false, false, false, false, false, true, false]);
});
