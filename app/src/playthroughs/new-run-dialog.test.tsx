import { open as pickFile } from "@tauri-apps/plugin-dialog";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { commands, type RunRow } from "@/bindings";
import { NewRunDialog } from "@/playthroughs/new-run-dialog";
import { useConfig } from "@/stores/config";
import { ROUTE, useRoute } from "@/stores/route";
import { useRuns } from "@/stores/runs";
import { runRow } from "@/test/fixtures";

/** The window's file drops, as the dialog's slot field last listened. */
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
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const onClose = vi.fn();

function show(rows: RunRow[], picked: string | null = null) {
  useConfig.setPath("config.targets", [
    { name: "Emu", app: "/a", mod_dir: "/m" },
    { name: "Native", app: "/b", mod_dir: "/n" },
  ]);
  useConfig.setPath("config.picked", picked);
  useRuns.setState({ rows, loaded: true });
  render(<NewRunDialog open onClose={onClose} />);
}

const field = (name: string) => screen.getByRole("textbox", { name });

/** Makes `runCreate` answer with a run called `FakeMade`. */
function spyCreate() {
  const made = runRow({ id: "made-id", name: "FakeMade" }).run;
  vi.spyOn(commands, "runs").mockResolvedValue({ status: "ok", data: [] });
  return vi
    .spyOn(commands, "runCreate")
    .mockResolvedValue({ status: "ok", data: made });
}

test("the target field lists the picked target first", () => {
  show([], "Native");
  const options = within(screen.getByRole("combobox", { name: "Target" }))
    .getAllByRole("option")
    .map((o) => o.textContent);
  expect(options).toEqual(["Native", "Emu"]);
});

test("the Archipelago section is hidden while there are no runs", () => {
  show([]);
  expect(screen.queryByText("Archipelago (Optional)")).toBeNull();
  expect(screen.queryByRole("button", { name: "Browse…" })).toBeNull();
  expect(screen.queryByRole("group", { name: "Kind" })).toBeNull();
});

test("with a run, an optional Archipelago section offers the slot file, and Create stays open", () => {
  show([runRow()]);
  expect(screen.getByText("Archipelago (Optional)")).toBeTruthy();
  expect(screen.getByText("Drop a slot's .apznx here")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Standard" })).toBeNull();
  expect(
    (screen.getByRole("button", { name: "Create" }) as HTMLButtonElement)
      .disabled,
  ).toBe(false);
});

test("Create makes the run and opens its Play page", async () => {
  const create = spyCreate();
  useRoute.setState({ ...ROUTE, tab: "Settings", section: "Shuffles" });
  show([], "Native");
  fireEvent.change(field("Name"), { target: { value: " Gauntlet " } });
  fireEvent.change(field("Description"), { target: { value: "Tuesday" } });
  fireEvent.click(screen.getByRole("button", { name: "Create" }));
  await waitFor(() =>
    expect(create).toHaveBeenCalledWith("Native", "Gauntlet", "Tuesday", {
      type: "standard",
    }),
  );
  await waitFor(() =>
    expect(useRoute.getState()).toMatchObject({ tab: "Play", run: "made-id" }),
  );
  expect(onClose).toHaveBeenCalled();
});

test("a blank name shows the next one as its placeholder and goes blank", async () => {
  const create = spyCreate();
  show([runRow({ name: "Playthrough 1" })]);
  expect(field("Name").getAttribute("placeholder")).toBe("Playthrough 2");
  fireEvent.click(screen.getByRole("button", { name: "Create" }));
  await waitFor(() =>
    expect(create).toHaveBeenCalledWith("Emu", "", "", { type: "standard" }),
  );
});

test("a run with no slot file is Standard", async () => {
  const create = spyCreate();
  show([runRow()]);
  fireEvent.click(screen.getByRole("button", { name: "Create" }));
  await waitFor(() =>
    expect(create).toHaveBeenCalledWith("Emu", "", "", { type: "standard" }),
  );
});

test("Browse picks a slot file, and the run is an Archipelago one", async () => {
  const create = spyCreate();
  vi.mocked(pickFile).mockResolvedValue("/seeds/AP_1_P1_Link.apznx");
  show([runRow()]);
  fireEvent.click(screen.getByRole("button", { name: "Browse…" }));
  expect(await screen.findByText("AP_1_P1_Link.apznx")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Create" }));
  await waitFor(() =>
    expect(create).toHaveBeenCalledWith("Emu", "", "", {
      type: "ap",
      file: "/seeds/AP_1_P1_Link.apznx",
    }),
  );
});

test("a cancelled Browse changes nothing, and a dropped .apznx fills the slot", async () => {
  vi.mocked(pickFile).mockResolvedValue(null);
  show([runRow()]);
  fireEvent.click(screen.getByRole("button", { name: "Browse…" }));
  await waitFor(() => expect(pickFile).toHaveBeenCalled());
  expect(screen.getByText("Drop a slot's .apznx here")).toBeTruthy();
  act(() => drops.send({ type: "drop", paths: ["/fake/Dropped.apznx"] }));
  expect(await screen.findByText("Dropped.apznx")).toBeTruthy();
});

test("Remove Slot File makes the run Standard again", async () => {
  const create = spyCreate();
  show([runRow()]);
  act(() => drops.send({ type: "drop", paths: ["/fake/Dropped.apznx"] }));
  fireEvent.click(
    await screen.findByRole("button", { name: "Remove Slot File" }),
  );
  expect(screen.getByText("Drop a slot's .apznx here")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Create" }));
  await waitFor(() =>
    expect(create).toHaveBeenCalledWith("Emu", "", "", { type: "standard" }),
  );
});

test("why a run couldn't be made shows in the dialog", async () => {
  vi.spyOn(commands, "runCreate").mockResolvedValue({
    status: "error",
    error: "No such target",
  });
  show([]);
  fireEvent.click(screen.getByRole("button", { name: "Create" }));
  expect(await screen.findByText(/No such target/)).toBeTruthy();
  expect(onClose).not.toHaveBeenCalled();
});
