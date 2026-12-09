import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import {
  act,
  cleanup,
  fireEvent,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { commands, type RunRow } from "@/bindings";
import { init } from "@/stores/ap";
import { ROUTE, useRoute } from "@/stores/route";
import { runRow, summary } from "@/test/fixtures";
import { showRun, TARGET } from "@/test/run-play";

vi.mock("@/stores/ap", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@/stores/ap")>()),
  init: vi.fn(() => Promise.resolve()),
}));

beforeEach(() => {
  mockIPC(() => {});
  vi.mocked(init).mockClear();
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  clearMocks();
  useRoute.setState(ROUTE);
});

/** An Archipelago run in `state`, made from a slot file. */
const ap = (state: RunRow["state"]): RunRow =>
  runRow(
    { target: TARGET.name, kind: { type: "ap", file: "/f/FakeSlot.apznx" } },
    {
      state,
      seed: state === "new" ? null : summary({ id: 4, ap_slot: "FakeSlot" }),
    },
  );

test("an Archipelago run is its card and its slot, with no folders", () => {
  showRun(ap("new"));
  expect(screen.getByRole("heading", { name: "FakeRun" })).toBeTruthy();
  expect(screen.getByText("FakeSlot.apznx")).toBeTruthy();
  expect(screen.queryByRole("tab")).toBeNull();
  expect(screen.queryByText("New Seed")).toBeNull();
});

test("an Archipelago run generates from its file, with no seed to type", async () => {
  const generate = vi
    .spyOn(commands, "runGenerate")
    .mockResolvedValue({ status: "error", error: "FakeStop" });
  showRun(ap("new"));
  expect(screen.queryByRole("textbox", { name: "Seed" })).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Generate" }));
  await waitFor(() =>
    expect(generate).toHaveBeenCalledWith("fake-run", null, expect.anything()),
  );
});

test("a started Archipelago run shows its room, and has no Reroll", () => {
  showRun(ap("started"));
  expect(screen.getByLabelText("Server")).toBeTruthy();
  expect(screen.getByRole("button", { name: "Continue" })).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Reroll" })).toBeNull();
  expect(
    screen.queryByRole("button", { name: "Save to Favorites" }),
  ).toBeNull();
});

test("only an Archipelago run listens to the client", () => {
  showRun(runRow({ target: TARGET.name }));
  expect(init).not.toHaveBeenCalled();
  cleanup();
  showRun(ap("ready"));
  expect(init).toHaveBeenCalledOnce();
});

test("a standard run shows its card above its Settings section", () => {
  showRun(runRow({ target: TARGET.name }));
  const page = screen.getByRole("heading", { name: "FakeRun" });
  const folders = screen.getByRole("region", { name: "Settings" });
  expect(
    page.compareDocumentPosition(folders) & Node.DOCUMENT_POSITION_FOLLOWING,
  ).toBeTruthy();
});

test("a run that isn't in the list shows an empty page", () => {
  showRun(runRow({ target: TARGET.name }));
  expect(screen.getByRole("heading", { name: "FakeRun" })).toBeTruthy();
  act(() => useRoute.setState({ ...ROUTE, tab: "Play", run: "gone" }));
  expect(screen.queryByRole("heading", { name: "FakeRun" })).toBeNull();
  expect(screen.queryByRole("tab")).toBeNull();
});
