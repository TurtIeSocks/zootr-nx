import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  within,
} from "@testing-library/react";
import {
  afterEach,
  beforeEach,
  expect,
  type MockInstance,
  test,
  vi,
} from "vitest";
import { commands, type ModNote, type Overlay } from "@/bindings";
import { full } from "@/lib/config";
import { AddModButton } from "@/routes/settings/add-mod-button";
import { ModsList } from "@/routes/settings/mods-list";
import { useConfig } from "@/stores/config";
import { useSeeds } from "@/stores/seeds";

const open = vi.fn();
vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: (o: unknown) => open(o),
}));

const FILES: Record<string, string[] | null> = {
  "/mods/top": ["Tex/A.bntx.zs", "Tex/B.bntx.zs"],
  "/mods/low/romfs": [
    "Tex/B.bntx.zs",
    "Tex/C.bntx.zs",
    "Model/D.bfres.zs",
    "Mals/EUen.sarc",
  ],
  "/mods/gone": null,
};

let setConfig: MockInstance<typeof commands.setConfig>;

beforeEach(() => {
  setConfig = vi
    .spyOn(commands, "setConfig")
    .mockResolvedValue({ status: "ok", data: [] });
  vi.spyOn(commands, "modFiles").mockImplementation(async (path) => {
    const files = FILES[path] ?? null;
    return {
      status: "ok",
      data: files && { files, code: path === "/mods/top" },
    };
  });
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  useSeeds.setPath("modNotes", []);
});

/** Opens the menu of mod `name` and picks `item`. */
async function menu(name: string, item: string | RegExp) {
  fireEvent.keyDown(screen.getByRole("button", { name: `${name} menu` }), {
    key: "Enter",
  });
  fireEvent.click(await screen.findByRole("menuitem", { name: item }));
}

const show = (overlays: Overlay[]) => {
  useConfig.setPath("config", full({ overlays }));
  render(
    <>
      <AddModButton />
      <ModsList />
    </>,
  );
};

const TOP = { path: "/mods/top", on: true };
const LOW = { path: "/mods/low/romfs", on: true };

/** The overlays the last save sent. */
const saved = () => setConfig.mock.lastCall?.[0].overlays;

test("Open folder shows the folder in the file browser", async () => {
  const reveal = vi
    .spyOn(commands, "revealMod")
    .mockResolvedValue({ status: "ok", data: null });
  show([TOP]);
  await menu("top", "Open folder");
  expect(reveal).toHaveBeenCalledWith("/mods/top");
});

test("each mod shows its files, what it shares above it, and a gone folder", async () => {
  show([TOP, LOW, { path: "/mods/gone", on: true }]);
  expect(
    await screen.findByText("1 file also in top, which wins them"),
  ).toBeTruthy();
  expect(screen.getByText("2 files")).toBeTruthy();
  expect(screen.getByText("4 files")).toBeTruthy();
  expect(screen.getByText("low")).toBeTruthy();
  expect(screen.getByText("Folder not found: seeds skip it")).toBeTruthy();
  expect(screen.getByText(/Ships code patches/)).toBeTruthy();
});

test("each mod draws a chip for each kind it changes, the most first", async () => {
  show([TOP, LOW]);
  const low = await screen.findByRole("list", { name: "What low changes" });
  expect(
    within(low)
      .getAllByRole("listitem")
      .map((li) => li.textContent),
  ).toEqual(["2 textures", "1 model", "1 text"]);
  const top = screen.getByRole("list", { name: "What top changes" });
  expect(within(top).getByRole("listitem").textContent).toBe("2 textures");
});

test("Show files lists the files a higher mod wins, and Hide takes them away", async () => {
  show([TOP, LOW]);
  await screen.findByText(/top, which wins them/);
  expect(screen.queryByText("Tex/B.bntx.zs")).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Show files" }));
  expect(screen.getByText("Tex/B.bntx.zs")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Hide files" }));
  expect(screen.queryByText("Tex/B.bntx.zs")).toBeNull();
});

test("the last seed's notes put a mod's text lines under it", async () => {
  const note: ModNote = {
    line: "low: 2 text lines left as the seed wrote them",
    pieces: ["Mals/EUen.sarc/A.msbt:L1", "Mals/EUen.sarc/A.msbt:L2"],
    name: "low",
    kind: "line",
  };
  useSeeds.setPath("modNotes", [note]);
  show([TOP, LOW]);
  expect(
    await screen.findByText("2 text lines left as the seed wrote them"),
  ).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Show lines" }));
  expect(screen.getByText("Mals/EUen.sarc/A.msbt:L2")).toBeTruthy();
});

test("an off mod says so", async () => {
  show([{ ...TOP, on: false }]);
  await screen.findByText("2 files");
  expect(screen.getByText("Off")).toBeTruthy();
});

test("Locate points a mod whose folder is gone at the folder picked", async () => {
  show([TOP, { path: "/mods/gone", on: true }]);
  open.mockResolvedValue("/mods/found");
  fireEvent.click(await screen.findByRole("button", { name: "Locate…" }));
  await vi.waitFor(() =>
    expect(saved()).toEqual([TOP, { path: "/mods/found", on: true }]),
  );
});

test("a mod switched off keeps its place and shares nothing", async () => {
  show([TOP, LOW]);
  await screen.findByText(/which wins them/);
  fireEvent.click(screen.getByRole("switch", { name: "Use top" }));
  await vi.waitFor(() => expect(saved()).toEqual([{ ...TOP, on: false }, LOW]));
  expect(screen.queryByText(/which wins them/)).toBeNull();
});

test("Remove takes a mod off the list", async () => {
  show([TOP, LOW]);
  await menu("top", /^Remove/);
  await vi.waitFor(() => expect(saved()).toEqual([LOW]));
});

test("Add mod puts a picked folder at the bottom, once", async () => {
  show([TOP]);
  open.mockResolvedValue("/mods/new");
  fireEvent.click(screen.getByRole("button", { name: /Add mod/ }));
  await vi.waitFor(() =>
    expect(saved()).toEqual([TOP, { path: "/mods/new", on: true }]),
  );
  setConfig.mockClear();
  open.mockResolvedValue("/mods/top");
  fireEvent.click(screen.getByRole("button", { name: /Add mod/ }));
  await vi.waitFor(() => expect(open).toHaveBeenCalledTimes(2));
  expect(setConfig).not.toHaveBeenCalled();
});

test("a mod dragged up by the keyboard goes above the one it passed", async () => {
  // jsdom lays nothing out: each row stands 40px below the one before.
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(
    function (this: Element) {
      const row = this.closest("li");
      const rows = row?.parentElement?.children ?? [];
      const i = row ? [...rows].indexOf(row) : 0;
      return new DOMRect(0, i * 40, 400, 40);
    },
  );
  show([TOP, LOW]);
  const handle = screen.getByRole("button", { name: "Move low" });
  act(() => handle.focus());
  // Each key lets the drag settle first, as a person's would.
  for (const code of ["Space", "ArrowUp", "Space"]) {
    await act(async () => {
      fireEvent.keyDown(handle, { code });
      await new Promise((r) => setTimeout(r, 20));
    });
  }
  await vi.waitFor(() => expect(saved()).toEqual([LOW, TOP]));
});
