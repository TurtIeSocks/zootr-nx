import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import {
  afterEach,
  beforeEach,
  expect,
  type MockInstance,
  test,
  vi,
} from "vitest";
import { commands, type Overlay } from "@/bindings";
import { full } from "@/lib/config";
import { ModsList } from "@/settings/mods-list";
import { useConfig } from "@/stores/config";

const open = vi.fn();
vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: (o: unknown) => open(o),
}));

const FILES: Record<string, string[] | null> = {
  "/mods/top": ["Tex/A.bntx.zs", "Tex/B.bntx.zs"],
  "/mods/low/romfs": ["Tex/B.bntx.zs", "Tex/C.bntx.zs"],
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
});

const show = (overlays: Overlay[]) => {
  useConfig.setPath("config", full({ overlays }));
  render(<ModsList />);
};

const TOP = { path: "/mods/top", on: true };
const LOW = { path: "/mods/low/romfs", on: true };

/** The overlays the last save sent. */
const saved = () => setConfig.mock.lastCall?.[0].overlays;

test("each mod shows its files, what it shares above it, and a gone folder", async () => {
  show([TOP, LOW, { path: "/mods/gone", on: true }]);
  expect(await screen.findByText("1 file also in top: top wins")).toBeTruthy();
  expect(screen.getAllByText("2 files")).toHaveLength(2);
  expect(screen.getByText("low")).toBeTruthy();
  expect(screen.getByText("Folder not found: seeds skip it")).toBeTruthy();
  expect(
    screen.getByText(/code patches \(exefs\) aren't applied/),
  ).toBeTruthy();
});

test("a mod switched off keeps its place and shares nothing", async () => {
  show([TOP, LOW]);
  await screen.findByText(/top wins/);
  fireEvent.click(screen.getByRole("switch", { name: "Use top" }));
  await vi.waitFor(() => expect(saved()).toEqual([{ ...TOP, on: false }, LOW]));
  expect(screen.queryByText(/top wins/)).toBeNull();
});

test("Remove takes a mod off the list", async () => {
  show([TOP, LOW]);
  fireEvent.click(screen.getByRole("button", { name: "Remove top" }));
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
