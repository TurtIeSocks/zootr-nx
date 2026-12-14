import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import {
  act,
  cleanup,
  fireEvent,
  render,
  renderHook,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { type Build, commands } from "@/bindings";
import { PlayButton } from "@/features/generate/play-button";
import { PlayDialogs } from "@/features/generate/play-dialogs";
import { usePlay } from "@/features/generate/use-play";
import { full } from "@/lib/config";
import { RequestProvider } from "@/lib/request-provider";
import { useConfig } from "@/stores/config";
import { useSeeds } from "@/stores/seeds";
import { runRow } from "@/test/fixtures";

beforeEach(() => mockIPC(() => {}));
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  clearMocks();
});

const row = runRow({ id: "fake-run", target: "FakeOne" }, { state: "ready" });
const STALE: Build = { status: { kind: "stale" }, text: null, command: true };
const ASKED = "Rebuild FakeOne first?";

/** Shows the button and the menu's dialogs of one run on a stale build.
 * Gives the menu's click. */
function show(both = true) {
  useConfig.setPath(
    "config",
    full({ targets: [{ name: "FakeOne", app: "/a", mod_dir: "/m" }] }),
  );
  useSeeds.setPath("status", {
    game: true,
    targets: [
      {
        name: "FakeOne",
        app: true,
        mod_dir: true,
        running: false,
        build: STALE,
      },
    ],
  });
  render(
    <RequestProvider>
      <PlayDialogs row={row} owner="menu" />
      {both && <PlayButton row={row} />}
    </RequestProvider>,
  );
  // The menu's click, which a test presses without its menu.
  const { result } = renderHook(() => usePlay(row, "menu"), {
    wrapper: RequestProvider,
  });
  return () => act(() => result.current());
}

const launch = () => {
  vi.spyOn(commands, "status").mockResolvedValue({
    status: "ok",
    data: { game: true, targets: [] },
  });
  vi.spyOn(commands, "history").mockResolvedValue({
    status: "ok",
    data: { installed: null, entries: [], ap_refresh: false },
  });
  vi.spyOn(commands, "runs").mockResolvedValue({ status: "ok", data: [row] });
  return vi.spyOn(commands, "runLaunch").mockResolvedValue({
    status: "ok",
    data: row.run,
  });
};

test("the menu's Play on a stale build asks, and Play Anyway launches", async () => {
  const run = launch();
  const menu = show(false);
  menu();
  expect(await screen.findByText(ASKED)).toBeTruthy();
  expect(run).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: "Play Anyway" }));
  await waitFor(() => expect(run).toHaveBeenCalledOnce());
});

test("Cancel leaves no ask and starts nothing", async () => {
  const run = launch();
  const menu = show(false);
  menu();
  await screen.findByText(ASKED);
  fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
  await waitFor(() => expect(screen.queryByText(ASKED)).toBeNull());
  expect(useSeeds.getState().asks).toEqual({ "fake-run:menu": {} });
  expect(run).not.toHaveBeenCalled();
});

test("Escape leaves no ask and starts nothing", async () => {
  const run = launch();
  const menu = show(false);
  menu();
  fireEvent.keyDown(await screen.findByRole("dialog"), { key: "Escape" });
  await waitFor(() => expect(screen.queryByText(ASKED)).toBeNull());
  expect(useSeeds.getState().asks).toEqual({ "fake-run:menu": {} });
  expect(run).not.toHaveBeenCalled();
});

test("the button's ask isn't the menu's: one dialog opens", async () => {
  launch();
  show();
  fireEvent.click(
    screen.getAllByRole("button", { name: "Play" })[0] as Element,
  );
  await screen.findByText(ASKED);
  expect(screen.getAllByText(ASKED)).toHaveLength(1);
  expect(useSeeds.getState().asks["fake-run:menu"]).toBeUndefined();
});

test("mounting a Play's dialogs writes nothing to the seeds store", () => {
  const writes = vi.fn();
  const off = useSeeds.subscribe((s, prev) => {
    if (s.asks !== prev.asks) writes();
  });
  render(
    <RequestProvider>
      {["a", "b", "c"].map((id) => (
        <PlayDialogs
          key={id}
          row={runRow({ id }, { state: "ready" })}
          owner="menu"
        />
      ))}
    </RequestProvider>,
  );
  off();
  expect(writes).not.toHaveBeenCalled();
});
