import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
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
import { type Build, commands } from "@/bindings";
import { PlayButton } from "@/features/generate/play-button";
import { full } from "@/lib/config";
import { RequestProvider } from "@/lib/request-provider";
import { useConfig } from "@/stores/config";
import { useSeeds } from "@/stores/seeds";
import { runRow } from "@/test/fixtures";
import { toasted } from "@/test/toasts";

beforeEach(() => mockIPC(() => {}));
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  clearMocks();
});

const row = runRow({ id: "fake-run", target: "FakeOne" }, { state: "ready" });

/** What each backend read answers once a run's action is done. */
function reads() {
  vi.spyOn(commands, "status").mockResolvedValue({
    status: "ok",
    data: { game: true, targets: [] },
  });
  vi.spyOn(commands, "history").mockResolvedValue({
    status: "ok",
    data: { installed: null, entries: [], ap_refresh: false },
  });
  vi.spyOn(commands, "runs").mockResolvedValue({ status: "ok", data: [row] });
}

/** A launch that works. */
const launches = () => {
  reads();
  return vi
    .spyOn(commands, "runLaunch")
    .mockResolvedValue({ status: "ok", data: row.run });
};

/** Renders the button for a run on FakeOne. */
function show() {
  useConfig.setPath(
    "config",
    full({ targets: [{ name: "FakeOne", app: "/a", mod_dir: "/m" }] }),
  );
  render(
    <RequestProvider>
      <PlayButton row={row} />
    </RequestProvider>,
  );
}

const play = () => screen.getByRole("button", { name: "Play" });

/** A build whose hook patch changed, that the app can rebuild. */
const STALE: Build = {
  status: { kind: "stale" },
  text: "FakeOne needs a rebuild: its hook patch changed since the last build",
  command: true,
};

/** The status of FakeOne's game, built with `build`, running or not. */
function built(build: Build | null, running = false) {
  useSeeds.setPath("status", {
    game: true,
    targets: [{ name: "FakeOne", app: true, mod_dir: true, running, build }],
  });
}

test("Play launches the run, not the target", async () => {
  const launch = launches();
  const plain = vi.spyOn(commands, "play");
  show();
  fireEvent.click(play());
  await waitFor(() =>
    expect(launch).toHaveBeenCalledWith("fake-run", expect.anything()),
  );
  expect(plain).not.toHaveBeenCalled();
});

test("Play on a stale target asks first, and Play Anyway launches", async () => {
  const launch = launches();
  built(STALE);
  show();
  fireEvent.click(play());
  expect(await screen.findByText("Rebuild FakeOne first?")).toBeTruthy();
  expect(launch).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: "Play Anyway" }));
  await waitFor(() => expect(launch).toHaveBeenCalledOnce());
  expect(screen.queryByText("Rebuild FakeOne first?")).toBeNull();
});

test("Play on a target that holds the patch until it's accepted says how, and plays", async () => {
  const launch = launches();
  built({
    status: { kind: "unaccepted" },
    text: "FakeOne won't run the randomizer's code until you accept it\n\nAccept it in the Mods tab.",
    command: false,
  });
  show();
  fireEvent.click(play());
  const dialog = within(await screen.findByRole("dialog"));
  expect(dialog.getByText("Accept zootr in FakeOne?")).toBeTruthy();
  expect(dialog.getByText(/Accept it in the Mods tab/)).toBeTruthy();
  expect(dialog.queryByRole("button", { name: "Rebuild and Play" })).toBeNull();
  expect(launch).not.toHaveBeenCalled();
  fireEvent.click(dialog.getByRole("button", { name: "Play" }));
  await waitFor(() => expect(launch).toHaveBeenCalledOnce());
});

test("Rebuild and Play launches once the build is current", async () => {
  const launch = launches();
  const rebuild = vi
    .spyOn(commands, "rebuild")
    .mockResolvedValue({ status: "ok", data: null });
  built(STALE);
  show();
  fireEvent.click(play());
  fireEvent.click(
    await screen.findByRole("button", { name: "Rebuild and Play" }),
  );
  await waitFor(() => expect(launch).toHaveBeenCalledOnce());
  expect(rebuild).toHaveBeenCalledWith("FakeOne", expect.anything());
});

test("a rebuild that leaves the build stale toasts why and doesn't launch", async () => {
  const launch = launches();
  const still = "FakeOne's rebuild finished, but the build is still stale";
  vi.spyOn(commands, "rebuild").mockResolvedValue({
    status: "error",
    error: still,
  });
  built(STALE);
  show();
  fireEvent.click(play());
  fireEvent.click(
    await screen.findByRole("button", { name: "Rebuild and Play" }),
  );
  await toasted(still);
  expect(launch).not.toHaveBeenCalled();
});

test("a refused launch toasts why", async () => {
  reads();
  vi.spyOn(commands, "runLaunch").mockResolvedValue({
    status: "error",
    error: "FakeRefusal",
  });
  show();
  fireEvent.click(play());
  await toasted("FakeRefusal");
});

test("Play says why it can't start a target already running", () => {
  const launch = launches();
  built({ status: { kind: "current" }, text: null, command: true }, true);
  show();
  expect(play().getAttribute("aria-disabled")).toBe("true");
  fireEvent.click(play());
  expect(launch).not.toHaveBeenCalled();
});

test("an ask made after its button is gone doesn't show when it mounts again", async () => {
  built(STALE);
  let release: () => void = () => {};
  vi.spyOn(commands, "runDraft").mockImplementation(
    () =>
      new Promise((resolve) => {
        release = () => resolve({ status: "error", error: "FakeLate" });
      }),
  );
  const ui = render(
    <RequestProvider>
      <PlayButton row={row} />
    </RequestProvider>,
  );
  fireEvent.click(play());
  ui.unmount();
  await act(async () => {
    release();
    await new Promise((r) => setTimeout(r, 20));
  });
  render(
    <RequestProvider>
      <PlayButton row={row} />
    </RequestProvider>,
  );
  expect(screen.queryByText("Rebuild FakeOne first?")).toBeNull();
});
