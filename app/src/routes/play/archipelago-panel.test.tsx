import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { type ApStatus, commands, type Summary } from "@/bindings";
import { RoomCard } from "@/routes/play/room-card";
import { SlotCard } from "@/routes/play/slot-card";
import { useAp } from "@/stores/ap";
import { useLive } from "@/stores/live";
import { useSeeds } from "@/stores/seeds";
import { useUi } from "@/stores/ui";
import { useUpdate } from "@/stores/update";
import { runRow, summary } from "@/test/fixtures";

/** The window's file drops, as the slot card last listened for them. */
const drops = vi.hoisted(() => ({
  send: (_: unknown) => {},
}));
vi.mock("@tauri-apps/api/webview", () => ({
  getCurrentWebview: () => ({
    onDragDropEvent: (cb: (e: { payload: unknown }) => void) => {
      drops.send = (payload) => cb({ payload });
      return Promise.resolve(() => {});
    },
  }),
}));

const opened = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: opened }));
const savedTo = vi.hoisted(() => vi.fn());
const picked = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: picked, save: savedTo }));

const slot = summary({ id: 3, seed: "1", ap_slot: "FakeSlot" });

/** An Archipelago run, started with `seed` or whose seed History lost. */
const started = (seed: Summary | null) =>
  runRow(
    { kind: { type: "ap", file: "/f/FakeSlot.apznx" } },
    { state: "started", seed },
  );

/** Renders the room card of a started run with `installed`, the client at
 * `status` having said `log`, and the room kept as `server`. */
function show(
  status: ApStatus,
  log: string[] = [],
  { installed = slot as Summary | null, server = "" } = {},
) {
  useSeeds.setPath("status", { game: true, targets: [] });
  useLive.setPath("status", { state: "Attaching", reason: "" });
  useUi.setPath(
    "ap.rooms",
    server ? { [slot.id]: { server, password: "" } } : {},
  );
  useAp.setState({
    status,
    lines: log.map((text) => ({ time: 0, text })),
    error: null,
  });
  // Nothing stands in the way of an install.
  useSeeds.setState({ blocked: "", busy: false });
  render(<RoomCard row={started(installed)} />);
}

const button = (name: string | RegExp) =>
  screen.getByRole("button", { name }) as HTMLButtonElement;
const field = (name: string) => screen.getByLabelText(name) as HTMLInputElement;

afterEach(() => {
  cleanup();
  useUi.setPath("ap.rooms", {});
  vi.restoreAllMocks();
  clearMocks();
});

test("a run whose seed History lost has no room to connect to", () => {
  show("offline", [], { installed: null });
  expect(
    screen.getByText(
      "This run's seed is gone from History, so it has no room.",
    ),
  ).toBeTruthy();
  expect(screen.queryByLabelText("Server")).toBeNull();
});

test("a slot from the room page brings its server, and Connect uses it", async () => {
  const connect = vi
    .spyOn(commands, "apConnect")
    .mockResolvedValue({ status: "ok", data: null });
  const fromRoom = { ...slot, ap_server: "FakeRoom:38281" };
  show("offline", [], { installed: fromRoom });
  expect(field("Server").value).toBe("FakeRoom:38281");
  expect(screen.getByRole("status").textContent).toContain("FakeRoom:38281");
  fireEvent.click(button("Connect"));
  await waitFor(() =>
    expect(connect).toHaveBeenCalledWith(null, "FakeRoom:38281", null),
  );
});

test("a server typed over the room page's is the one kept", () => {
  const fromRoom = { ...slot, ap_server: "FakeRoom:38281" };
  show("offline", [], { installed: fromRoom });
  fireEvent.change(field("Server"), { target: { value: "localhost:1" } });
  expect(field("Server").value).toBe("localhost:1");
});

test("no room yet points at the server, then connects to the one typed", async () => {
  const connect = vi
    .spyOn(commands, "apConnect")
    .mockResolvedValue({ status: "ok", data: null });
  show("offline");
  expect(screen.getByRole("status").textContent).toContain("No room yet");
  fireEvent.click(button("Set Up Room"));
  expect(document.activeElement).toBe(field("Server"));
  fireEvent.change(field("Server"), { target: { value: "localhost:38281" } });
  expect(useUi.getState().ap.rooms[slot.id]?.server).toBe("localhost:38281");
  expect(screen.getByRole("status").textContent).toContain("Not connected");
  fireEvent.click(button("Connect"));
  await waitFor(() =>
    expect(connect).toHaveBeenCalledWith(null, "localhost:38281", null),
  );
});

test("Connect waits for the game", () => {
  show("offline", [], { server: "localhost:38281" });
  act(() => useLive.setPath("status", { state: "Waiting", reason: null }));
  const status = screen.getByRole("status");
  expect(status.textContent).toContain("Start the game first");
  expect(button("Connect").disabled).toBe(true);
});

test("connected, the fields lock and Disconnect leaves", () => {
  const leave = vi.spyOn(commands, "apDisconnect").mockResolvedValue();
  show("connected", [], {
    installed: { ...slot, death_link: true },
    server: "localhost:38281",
  });
  const status = screen.getByRole("status").textContent;
  expect(status).toContain("Connected as FakeSlot");
  expect(status).toContain("localhost:38281");
  expect(status).toContain("DeathLink");
  expect(field("Server").disabled).toBe(true);
  expect(field("Password").disabled).toBe(true);
  fireEvent.click(button("Disconnect"));
  expect(leave).toHaveBeenCalledOnce();
});

test("a lost connection reads Reconnecting, and Cancel stops it", () => {
  const leave = vi.spyOn(commands, "apDisconnect").mockResolvedValue();
  show("connecting", ["connected", "lost (closed), retrying in 5 s"], {
    server: "localhost:38281",
  });
  expect(screen.getByRole("status").textContent).toContain("Reconnecting");
  fireEvent.click(button("Cancel"));
  expect(leave).toHaveBeenCalledOnce();
});

test("a refusal reads as a sentence and Try again connects", async () => {
  const connect = vi
    .spyOn(commands, "apConnect")
    .mockResolvedValue({ status: "ok", data: null });
  show(
    "refused",
    ["refused: Archipelago refused connection: invalid or missing password"],
    { server: "localhost:38281" },
  );
  expect(screen.getByRole("status").textContent).toBe(
    "Refused: The password is wrong or missing.Try Again",
  );
  fireEvent.click(button("Try Again"));
  await waitFor(() => expect(connect).toHaveBeenCalledOnce());
});

test("a connect the client can't start says why", async () => {
  vi.spyOn(commands, "apConnect").mockResolvedValue({
    status: "error",
    error: "no seed is installed",
  });
  show("offline", [], { server: "x" });
  fireEvent.click(button("Connect"));
  expect((await screen.findByRole("alert")).textContent).toContain(
    "no seed is installed",
  );
});

test("the password shows and hides", () => {
  show("offline");
  expect(field("Password").type).toBe("password");
  fireEvent.click(button("Show password"));
  expect(field("Password").type).toBe("text");
});

test("each log line gets its kind, and the filter keeps its own", () => {
  show("connected", [
    "connecting",
    "connected",
    "sent Fake Chest",
    "received Fake Sword from FakeFriend",
    "DeathLink: FakeFriend died",
    "goal sent",
    "lost (closed), retrying in 5 s",
    "something broke",
  ]);
  const kinds = () =>
    [...screen.getByRole("list", { name: "Client Log" }).children].map(
      (li) => (li as HTMLElement).dataset.kind,
    );
  expect(kinds()).toEqual([
    "room",
    "room",
    "sent",
    "received",
    "death",
    "goal",
    "lost",
    "trouble",
  ]);
  fireEvent.click(button("Items"));
  expect(kinds()).toEqual(["sent", "received"]);
  fireEvent.click(button("Room"));
  expect(kinds()).not.toContain("sent");
  expect(kinds()).toHaveLength(6);
});

test("Copy log puts every line on the clipboard", async () => {
  const writeText = vi.fn(() => Promise.resolve());
  Object.assign(navigator, { clipboard: { writeText } });
  show("connected", ["connected", "sent Fake Chest"]);
  fireEvent.click(button("Copy log"));
  await waitFor(() => expect(writeText).toHaveBeenCalledOnce());
  expect(writeText.mock.calls[0]).toEqual([
    expect.stringMatching(/ connected\n.* sent Fake Chest$/),
  ]);
});

test("a build without the apworld opens the release's, and a player is told what to ask for", async () => {
  vi.spyOn(commands, "apworldBundled").mockResolvedValue(false);
  useUpdate.setPath("current", "1.2.3");
  render(<SlotCard row={slotRow()} />);
  await act(async () => {});
  expect(screen.getByText(/Your host sends your .apznx/)).toBeTruthy();
  fireEvent.click(button("Save apworld"));
  expect(opened).toHaveBeenLastCalledWith(
    "https://github.com/TurtIeSocks/zootr-nx/releases/download/v1.2.3/znx.apworld",
  );
  fireEvent.click(button("Setup Guide"));
  expect(opened).toHaveBeenLastCalledWith(
    expect.stringMatching(/ap\/znx\/docs\/setup_en\.md$/),
  );
});

test("a release build saves its own apworld where the host picks", async () => {
  vi.spyOn(commands, "apworldBundled").mockResolvedValue(true);
  const save = vi
    .spyOn(commands, "saveApworld")
    .mockResolvedValue({ status: "ok", data: null });
  savedTo.mockResolvedValue("/fake/znx.apworld");
  useUpdate.setPath("current", "1.2.3");
  render(<SlotCard row={slotRow()} />);
  await act(async () => {});
  fireEvent.click(button("Save apworld"));
  expect(await screen.findByRole("button", { name: "Saved" })).toBeTruthy();
  expect(save).toHaveBeenCalledWith("/fake/znx.apworld");
  expect(opened).not.toHaveBeenCalled();
});

/** An Archipelago run not started, built from `file`. */
const slotRow = (file = "/f/FakeSlot.apznx", seed: Summary | null = null) =>
  runRow(
    { name: "FakeRun", kind: { type: "ap", file } },
    { state: seed ? "ready" : "new", seed },
  );

test("the slot card names the file the run builds from, and its slot once made", () => {
  const { rerender } = render(<SlotCard row={slotRow()} />);
  expect(screen.getByText("FakeSlot.apznx")).toBeTruthy();
  expect(screen.getByText(/It brings its own settings\./)).toBeTruthy();
  rerender(<SlotCard row={slotRow("/f/FakeSlot.apznx", slot)} />);
  expect(screen.getByText(/Installed now: FakeSlot\./)).toBeTruthy();
});

test("a run whose file wasn't kept asks for one", () => {
  render(<SlotCard row={slotRow("")} />);
  expect(screen.getByText("Drop a slot's .apznx here")).toBeTruthy();
  expect(screen.getByText(/slot file wasn't kept/)).toBeTruthy();
});

/** Spies on the run's update, which the file replaces the slot through. */
function replacing(result: { status: "error"; error: string } | null = null) {
  mockIPC(() => {});
  vi.spyOn(commands, "runs").mockResolvedValue({ status: "ok", data: [] });
  vi.spyOn(commands, "status").mockResolvedValue({
    status: "ok",
    data: { game: true, targets: [] },
  });
  vi.spyOn(commands, "history").mockResolvedValue({
    status: "ok",
    data: { installed: null, entries: [], ap_refresh: false },
  });
  const row = slotRow();
  const update = vi
    .spyOn(commands, "runUpdate")
    .mockResolvedValue(result ?? { status: "ok", data: row.run });
  render(<SlotCard row={row} />);
  return update;
}

test("an .apznx dropped on the window replaces the run's slot file", async () => {
  const update = replacing();
  drops.send({ type: "enter", paths: ["/fake/Other.apznx"] });
  await waitFor(() =>
    expect(document.querySelector("[data-over=true]")).not.toBeNull(),
  );
  drops.send({
    type: "drop",
    paths: ["/fake/notes.txt", "/fake/Other.apznx"],
  });
  await waitFor(() =>
    expect(update).toHaveBeenCalledWith(
      "fake-run",
      "FakeRun",
      "",
      "FakeTarget",
      "/fake/Other.apznx",
    ),
  );
});

test("Browse picks the file, and a cancel does nothing", async () => {
  const update = replacing();
  picked.mockResolvedValueOnce(null);
  fireEvent.click(button("Browse…"));
  await waitFor(() => expect(picked).toHaveBeenCalled());
  expect(update).not.toHaveBeenCalled();
  picked.mockResolvedValueOnce("/fake/Other.apznx");
  fireEvent.click(button("Browse…"));
  await waitFor(() =>
    expect(update).toHaveBeenCalledWith(
      "fake-run",
      "FakeRun",
      "",
      "FakeTarget",
      "/fake/Other.apznx",
    ),
  );
});

test("a file the backend refuses says why under the card", async () => {
  replacing({ status: "error", error: "a seed for Other, not znx" });
  drops.send({ type: "drop", paths: ["/fake/Other.apznx"] });
  expect((await screen.findByRole("alert")).textContent).toContain(
    "a seed for Other, not znx",
  );
});

test("a file dropped while a seed is being made is turned away, and says why", async () => {
  const update = replacing();
  act(() => useSeeds.setState({ busy: true }));
  act(() => drops.send({ type: "drop", paths: ["/fake/Other.apznx"] }));
  expect((await screen.findByRole("alert")).textContent).toContain(
    "The file wasn't opened. A seed is already being made",
  );
  expect(update).not.toHaveBeenCalled();
  expect(button("Browse…").getAttribute("aria-disabled")).toBe("true");
  act(() => useSeeds.setState({ busy: false }));
  expect(screen.queryByRole("alert")).toBeNull();
});
