import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { commands, type SaveSnapshot } from "@/bindings";
import { RestoreDialog } from "@/features/runs/restore-dialog";
import { useSeeds } from "@/stores/seeds";
import { runRow } from "@/test/fixtures";

beforeEach(() => mockIPC(() => {}));
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  clearMocks();
  useSeeds.setPath("status.targets", []);
});

const AT = new Date(2026, 11, 10, 0, 1).getTime() / 1000;

const snapshot = (over: Partial<SaveSnapshot>): SaveSnapshot => ({
  name: `${AT}-launch`,
  at: AT,
  why: "launch",
  played: 7_246,
  found: 214,
  ...over,
});

const row = runRow(
  { id: "fake-run", name: "FakeRun", target: "Emu", started: 1 },
  { state: "started" },
);

function show(list: SaveSnapshot[]) {
  vi.spyOn(commands, "runSnapshots").mockResolvedValue({
    status: "ok",
    data: list,
  });
  const restore = vi
    .spyOn(commands, "runRestore")
    .mockResolvedValue({ status: "ok", data: null });
  vi.spyOn(commands, "runs").mockResolvedValue({ status: "ok", data: [row] });
  const onClose = vi.fn();
  render(<RestoreDialog row={row} open onClose={onClose} />);
  return { restore, onClose };
}

const button = (name: string | RegExp) =>
  screen.getByRole("button", { name }) as HTMLButtonElement;

test("it lists each snapshot's when, why, play time and checks, and restores one after asking", async () => {
  const older = snapshot({
    name: `${AT - 3600}-seed`,
    at: AT - 3600,
    why: "seed",
    played: 117,
    found: null,
  });
  const { restore, onClose } = show([snapshot({}), older]);
  await screen.findByText("Dec 10 00:01");
  expect(
    screen.getByText("Before a launch · 2:00:46 · 214 checks"),
  ).toBeTruthy();
  expect(screen.getByText("Before a seed change · 0:01:57")).toBeTruthy();
  expect(button("Restore…").disabled).toBe(true);
  fireEvent.click(screen.getByRole("radio", { name: /Before a launch/ }));
  fireEvent.click(button("Restore…"));
  expect(screen.getByText(/kept as a snapshot first/)).toBeTruthy();
  expect(restore).not.toHaveBeenCalled();
  fireEvent.click(button("Restore"));
  await waitFor(() => expect(onClose).toHaveBeenCalled());
  expect(restore).toHaveBeenCalledWith("fake-run", `${AT}-launch`);
});

test("it holds the restore off while the run's game runs", async () => {
  useSeeds.setPath("status.targets", [
    { name: "Emu", app: true, mod_dir: true, running: true },
  ]);
  show([snapshot({})]);
  fireEvent.click(await screen.findByRole("radio"));
  expect(button("Restore…").disabled).toBe(true);
  expect(screen.getByText("Close the game first.")).toBeTruthy();
});

test("a run with no snapshots says when they're taken", async () => {
  show([]);
  expect(await screen.findByText(/No snapshots yet/)).toBeTruthy();
});
