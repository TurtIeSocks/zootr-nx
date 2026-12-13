import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { commands } from "@/bindings";
import { RunMenu } from "@/features/runs/run-menu";
import { runRow, summary } from "@/test/fixtures";

beforeEach(() => mockIPC(() => {}));
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  clearMocks();
});

/** Opens the run's menu. */
function open() {
  fireEvent.keyDown(screen.getByRole("button", { name: "FakeRun menu" }), {
    key: "Enter",
  });
}

test("Reinstall with this app builds the run's seed again", async () => {
  const reinstall = vi
    .spyOn(commands, "runReinstall")
    .mockResolvedValue({ status: "ok", data: null });
  vi.spyOn(commands, "runs").mockResolvedValue({ status: "ok", data: [] });
  vi.spyOn(commands, "status").mockResolvedValue({
    status: "ok",
    data: { game: true, targets: [] },
  });
  vi.spyOn(commands, "history").mockResolvedValue({
    status: "ok",
    data: { installed: null, entries: [], ap_refresh: false },
  });
  const row = runRow({ seed: "7" }, { state: "started", seed: summary() });
  render(<RunMenu row={row} moves />);
  open();
  fireEvent.click(
    await screen.findByRole("menuitem", { name: "Reinstall with this app" }),
  );
  await waitFor(() =>
    expect(reinstall).toHaveBeenCalledWith("fake-run", expect.anything()),
  );
  await act(async () => {});
});

test("a run with no seed has nothing to reinstall", async () => {
  render(<RunMenu row={runRow()} moves />);
  open();
  await screen.findByRole("menuitem", { name: "Delete…" });
  expect(
    screen.queryByRole("menuitem", { name: "Reinstall with this app" }),
  ).toBeNull();
});
