import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { commands, type RunRow } from "@/bindings";
import { ROUTE, useRoute } from "@/stores/route";
import { runRow } from "@/test/fixtures";
import { showRun, TARGET } from "@/test/run-play";

beforeEach(() => {
  mockIPC(() => {});
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  clearMocks();
  useRoute.setState(ROUTE);
});

/** A new run on Emu. */
const run = (over: Partial<RunRow["run"]> = {}): RunRow =>
  runRow(
    { id: "fake-run", name: "FakeRun", target: TARGET.name, ...over },
    { state: "new", seed: null },
  );

/** Spies on `runUpdate`, answering with the run. */
const spyUpdate = () =>
  vi
    .spyOn(commands, "runUpdate")
    .mockResolvedValue({ status: "ok", data: run().run });

const name = () => screen.getByRole("button", { name: "FakeRun" });
const field = (label: string) =>
  screen.getByRole("textbox", { name: label }) as HTMLInputElement;
const type = (label: string, value: string) =>
  fireEvent.change(field(label), { target: { value } });

test("the name is a heading holding a button, so a keyboard reaches it", () => {
  showRun(run());
  expect(screen.getByRole("heading", { name: "FakeRun" })).toBeTruthy();
  expect(name().getAttribute("type")).toBe("button");
  expect(name().closest("h2")).toBeTruthy();
});

test("a click turns the name into a field, and Enter saves it", async () => {
  const update = spyUpdate();
  showRun(run({ note: "keep" }));
  fireEvent.click(name());
  expect(field("Name").value).toBe("FakeRun");
  type("Name", "  Gauntlet ");
  fireEvent.keyDown(field("Name"), { key: "Enter" });
  await waitFor(() =>
    expect(update).toHaveBeenCalledWith(
      "fake-run",
      "Gauntlet",
      "keep",
      "Emu",
      null,
    ),
  );
  expect(screen.queryByRole("textbox", { name: "Name" })).toBeNull();
});

test("leaving the field saves the name too", async () => {
  const update = spyUpdate();
  showRun(run());
  fireEvent.click(name());
  type("Name", "Gauntlet");
  fireEvent.blur(field("Name"));
  await waitFor(() =>
    expect(update).toHaveBeenCalledWith(
      "fake-run",
      "Gauntlet",
      "",
      "Emu",
      null,
    ),
  );
});

test("Esc cancels the edit, and focus returns to the name", async () => {
  const update = spyUpdate();
  showRun(run());
  fireEvent.click(name());
  type("Name", "Gauntlet");
  fireEvent.keyDown(field("Name"), { key: "Escape" });
  expect(screen.queryByRole("textbox", { name: "Name" })).toBeNull();
  expect(screen.getByRole("heading", { name: "FakeRun" })).toBeTruthy();
  await waitFor(() => expect(document.activeElement).toBe(name()));
  expect(update).not.toHaveBeenCalled();
});

test("a blank name is refused and the old one stays", () => {
  const update = spyUpdate();
  showRun(run());
  fireEvent.click(name());
  type("Name", "   ");
  fireEvent.keyDown(field("Name"), { key: "Enter" });
  expect(update).not.toHaveBeenCalled();
  expect(screen.getByRole("heading", { name: "FakeRun" })).toBeTruthy();
});

test("a name left as it was saves nothing", () => {
  const update = spyUpdate();
  showRun(run());
  fireEvent.click(name());
  fireEvent.blur(field("Name"));
  expect(update).not.toHaveBeenCalled();
});

test("a blank description offers to add one, and Enter saves it", async () => {
  const update = spyUpdate();
  showRun(run());
  fireEvent.click(screen.getByRole("button", { name: "Add a description" }));
  type("Description", "Tuesday run");
  fireEvent.keyDown(field("Description"), { key: "Enter" });
  await waitFor(() =>
    expect(update).toHaveBeenCalledWith(
      "fake-run",
      "FakeRun",
      "Tuesday run",
      "Emu",
      null,
    ),
  );
});

test("Shift+Enter breaks the description's line instead of saving", () => {
  const update = spyUpdate();
  showRun(run({ note: "One" }));
  fireEvent.click(screen.getByRole("button", { name: "One" }));
  fireEvent.keyDown(field("Description"), { key: "Enter", shiftKey: true });
  expect(update).not.toHaveBeenCalled();
  expect(field("Description")).toBeTruthy();
});

test("a description can be cleared", async () => {
  const update = spyUpdate();
  showRun(run({ note: "One" }));
  fireEvent.click(screen.getByRole("button", { name: "One" }));
  type("Description", "");
  fireEvent.keyDown(field("Description"), { key: "Enter" });
  await waitFor(() =>
    expect(update).toHaveBeenCalledWith("fake-run", "FakeRun", "", "Emu", null),
  );
});

test("a save that fails leaves the old name", async () => {
  const update = vi
    .spyOn(commands, "runUpdate")
    .mockResolvedValue({ status: "error", error: "FakeWhy" });
  showRun(run());
  fireEvent.click(name());
  type("Name", "Gauntlet");
  fireEvent.keyDown(field("Name"), { key: "Enter" });
  await waitFor(() => expect(update).toHaveBeenCalled());
  await waitFor(() => expect(name()).toBeTruthy());
});
