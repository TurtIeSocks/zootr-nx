import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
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
import { commands, type Favorite, type RunRow } from "@/bindings";
import { NewRunDialog } from "@/features/runs/new-run-dialog";
import { useConfig } from "@/stores/config";
import { useRunDrafts } from "@/stores/draft";
import { ROUTE, useRoute } from "@/stores/route";
import { useRuns } from "@/stores/runs";
import { takeDraft } from "@/stores/seeds";
import { runRow, toggleDef } from "@/test/fixtures";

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
vi.mock("@/stores/seeds", async (original) => ({
  ...(await original<typeof import("@/stores/seeds")>()),
  takeDraft: vi.fn(async () => true),
}));

afterEach(() => {
  cleanup();
  clearMocks();
  vi.restoreAllMocks();
  vi.clearAllMocks();
});

const onClose = vi.fn();

const FAVORITES: Favorite[] = [
  { name: "Kakariko rush", time: 1, settings: { a: true, b: true } },
  { name: "Plain", time: 2, settings: {} },
];

function show(
  rows: RunRow[],
  picked: string | null = null,
  extra: { favorites?: Favorite[]; from?: string } = {},
) {
  useConfig.setPath("config.targets", [
    { name: "Emu", app: "/a", mod_dir: "/m" },
    { name: "Native", app: "/b", mod_dir: "/n" },
  ]);
  useConfig.setPath("config.picked", picked);
  useConfig.setPath("config.favorites", extra.favorites ?? []);
  useConfig.setPath("config.settings", { a: true });
  useConfig.setPath("schema", [toggleDef("a"), toggleDef("b")]);
  useRuns.setState({ rows, loaded: true });
  render(<NewRunDialog open onClose={onClose} from={extra.from} />);
}

const field = (name: string) => screen.getByRole("textbox", { name });
const radio = (name: RegExp | string) => screen.getByRole("radio", { name });
const create = () =>
  fireEvent.click(screen.getByRole("button", { name: "Create playthrough" }));

/** Makes `runCreate` answer with a run called `FakeMade`. */
function spyCreate() {
  const made = runRow({ id: "made-id", name: "FakeMade" }).run;
  vi.spyOn(commands, "runs").mockResolvedValue({ status: "ok", data: [] });
  return vi
    .spyOn(commands, "runCreate")
    .mockResolvedValue({ status: "ok", data: made });
}

test("Plays on lists the picked target first", () => {
  show([], "Native");
  const options = within(screen.getByRole("combobox", { name: "Plays on" }))
    .getAllByRole("option")
    .map((o) => o.textContent);
  expect(options).toEqual(["Native", "Emu"]);
});

test("Name is prefilled with the next playthrough's name, selected", () => {
  show([runRow({ name: "Playthrough 1" })]);
  const name = field("Name") as HTMLInputElement;
  expect(name.value).toBe("Playthrough 2");
  expect(document.activeElement).toBe(name);
  expect([name.selectionStart, name.selectionEnd]).toEqual([0, 13]);
});

test("Add a description reveals the textarea", () => {
  show([]);
  expect(screen.queryByRole("textbox", { name: "Description" })).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Add a description" }));
  expect(field("Description")).toBeTruthy();
  expect(
    screen.queryByRole("button", { name: "Add a description" }),
  ).toBeNull();
});

test("with no runs and no favorites: defaults picked, favorites disabled, nothing else", () => {
  show([]);
  expect(
    (radio(/Your defaults/) as HTMLButtonElement).getAttribute("aria-checked"),
  ).toBe("true");
  expect(radio(/Your defaults/).closest("label")?.textContent).toContain(
    "1 change from the base game",
  );
  const favorite = radio(/A favorite/) as HTMLButtonElement;
  expect(favorite.disabled).toBe(true);
  expect(favorite.closest("label")?.textContent).toContain("None saved yet");
  expect(
    screen.queryByRole("radio", { name: /Another playthrough/ }),
  ).toBeNull();
  expect(screen.queryByRole("radio", { name: /Archipelago slot/ })).toBeNull();
});

test("with a run, Another playthrough and Archipelago slot appear", () => {
  show([runRow()]);
  expect(radio(/Another playthrough/)).toBeTruthy();
  expect(radio(/Archipelago slot/)).toBeTruthy();
});

test("the picker follows the picked row, and the hint is not for a slot", () => {
  show([runRow({ id: "r1", name: "Gauntlet" })], null, {
    favorites: FAVORITES,
  });
  const hint = "You can still change any setting until you first play";
  expect(screen.queryByRole("combobox", { name: "Favorite" })).toBeNull();
  expect(screen.getByText(hint)).toBeTruthy();

  fireEvent.click(radio(/A favorite/));
  const favorites = within(screen.getByRole("combobox", { name: "Favorite" }))
    .getAllByRole("option")
    .map((o) => o.textContent);
  expect(favorites).toEqual([
    "Kakariko rush · 2 changes",
    "Plain · No changes",
  ]);
  expect(screen.getByText(hint)).toBeTruthy();

  fireEvent.click(radio(/Another playthrough/));
  expect(screen.queryByRole("combobox", { name: "Favorite" })).toBeNull();
  const runs = within(screen.getByRole("combobox", { name: "Playthrough" }))
    .getAllByRole("option")
    .map((o) => o.textContent);
  expect(runs).toEqual(["Gauntlet · No changes"]);

  fireEvent.click(radio(/Archipelago slot/));
  expect(screen.queryByRole("combobox", { name: "Playthrough" })).toBeNull();
  expect(screen.getByText("Drop a slot's .apznx here")).toBeTruthy();
  expect(screen.queryByText(hint)).toBeNull();
});

test("Create from the defaults makes a Standard run and opens it, taking no draft", async () => {
  const made = spyCreate();
  useRoute.setState({ ...ROUTE, tab: "Settings", section: "Shuffles" });
  show([], "Native");
  fireEvent.change(field("Name"), { target: { value: " Gauntlet " } });
  fireEvent.click(screen.getByRole("button", { name: "Add a description" }));
  fireEvent.change(field("Description"), { target: { value: "Tuesday" } });
  create();
  await waitFor(() =>
    expect(made).toHaveBeenCalledWith("Native", "Gauntlet", "Tuesday", {
      type: "standard",
    }),
  );
  await waitFor(() =>
    expect(useRoute.getState()).toMatchObject({ tab: "Play", run: "made-id" }),
  );
  expect(takeDraft).not.toHaveBeenCalled();
  expect(onClose).toHaveBeenCalled();
});

test("Create from a favorite loads the favorite into the new run", async () => {
  spyCreate();
  show([], null, { favorites: FAVORITES });
  fireEvent.click(radio(/A favorite/));
  fireEvent.change(screen.getByRole("combobox", { name: "Favorite" }), {
    target: { value: "Plain" },
  });
  create();
  await waitFor(() =>
    expect(takeDraft).toHaveBeenCalledWith({ Run: "made-id" }, FAVORITES[1]),
  );
});

test("Create from another playthrough loads that run's draft", async () => {
  spyCreate();
  const draft = {
    settings: { a: true },
    place: {},
    exclude: [],
    colors: {},
    audio: {},
  };
  useRunDrafts.setState({
    drafts: {
      r1: { ...draft, overlays: [], music: null, no_randomizer_tab: false },
    },
  });
  show([runRow({ id: "r1", name: "Gauntlet" })]);
  fireEvent.click(radio(/Another playthrough/));
  create();
  await waitFor(() =>
    expect(takeDraft).toHaveBeenCalledWith(
      { Run: "made-id" },
      expect.objectContaining(draft),
    ),
  );
});

test("`from` opens with Another playthrough picked and that run selected", async () => {
  spyCreate();
  useRunDrafts.setState({ drafts: {} });
  vi.spyOn(commands, "runDraft").mockResolvedValue({
    status: "ok",
    data: { settings: { b: true } },
  });
  show(
    [runRow({ id: "r1", name: "One" }), runRow({ id: "r2", name: "Two" })],
    null,
    { from: "r2" },
  );
  expect(radio(/Another playthrough/).getAttribute("aria-checked")).toBe(
    "true",
  );
  expect(
    (screen.getByRole("combobox", { name: "Playthrough" }) as HTMLSelectElement)
      .value,
  ).toBe("r2");
  create();
  await waitFor(() =>
    expect(takeDraft).toHaveBeenCalledWith(
      { Run: "made-id" },
      expect.objectContaining({ settings: { b: true } }),
    ),
  );
});

test("a slot needs its file before Create", () => {
  show([runRow()]);
  fireEvent.click(radio(/Archipelago slot/));
  expect(
    (
      screen.getByRole("button", {
        name: "Create playthrough",
      }) as HTMLButtonElement
    ).disabled,
  ).toBe(true);
});

test("Browse picks a slot file, and the run is an Archipelago one with no draft taken", async () => {
  const made = spyCreate();
  vi.mocked(pickFile).mockResolvedValue("/seeds/AP_1_P1_Link.apznx");
  show([runRow()]);
  fireEvent.click(radio(/Archipelago slot/));
  fireEvent.click(screen.getByRole("button", { name: "Browse…" }));
  expect(await screen.findByText("AP_1_P1_Link.apznx")).toBeTruthy();
  create();
  await waitFor(() =>
    expect(made).toHaveBeenCalledWith("Emu", "Playthrough 2", "", {
      type: "ap",
      file: "/seeds/AP_1_P1_Link.apznx",
    }),
  );
  expect(takeDraft).not.toHaveBeenCalled();
});

test("a cancelled Browse changes nothing, and a dropped .apznx fills the slot", async () => {
  vi.mocked(pickFile).mockResolvedValue(null);
  show([runRow()]);
  fireEvent.click(radio(/Archipelago slot/));
  fireEvent.click(screen.getByRole("button", { name: "Browse…" }));
  await waitFor(() => expect(pickFile).toHaveBeenCalled());
  expect(screen.getByText("Drop a slot's .apznx here")).toBeTruthy();
  act(() => drops.send({ type: "drop", paths: ["/fake/Dropped.apznx"] }));
  expect(await screen.findByText("Dropped.apznx")).toBeTruthy();
});

test("Remove Slot File empties the slot again", async () => {
  show([runRow()]);
  fireEvent.click(radio(/Archipelago slot/));
  act(() => drops.send({ type: "drop", paths: ["/fake/Dropped.apznx"] }));
  fireEvent.click(
    await screen.findByRole("button", { name: "Remove Slot File" }),
  );
  expect(screen.getByText("Drop a slot's .apznx here")).toBeTruthy();
});

test("why a run couldn't be made shows in the dialog", async () => {
  vi.spyOn(commands, "runCreate").mockResolvedValue({
    status: "error",
    error: "No such target",
  });
  show([]);
  create();
  expect(await screen.findByText(/No such target/)).toBeTruthy();
  expect(onClose).not.toHaveBeenCalled();
});

/** Makes `shareSettings` read a code as seed 31 with one setting on and
 * two checks pinned. */
const spyShare = (seed: string | null = "31") =>
  vi.spyOn(commands, "shareSettings").mockResolvedValue({
    status: "ok",
    data: { seed, settings: { a: true }, pins: 2, test: {} as never },
  });

/** Makes `runGenerate` stop at once, as the steps aren't under test. */
const spyGenerate = () => {
  mockIPC(() => {});
  return vi
    .spyOn(commands, "runGenerate")
    .mockResolvedValue({ status: "error", error: "FakeStop" });
};

test("From a share string or seed is offered with no runs, and needs a code or a number", () => {
  show([]);
  fireEvent.click(radio(/From a share string or seed/));
  const create = screen.getByRole("button", {
    name: "Create playthrough",
  }) as HTMLButtonElement;
  expect(create.disabled).toBe(true);
  fireEvent.change(field("Share string or seed"), {
    target: { value: "five" },
  });
  expect(create.disabled).toBe(true);
  fireEvent.change(field("Share string or seed"), { target: { value: "5" } });
  expect(create.disabled).toBe(false);
});

test("a pasted share string shows its seed and settings before Create", async () => {
  const read = spyShare();
  show([]);
  fireEvent.click(radio(/From a share string or seed/));
  fireEvent.change(field("Share string or seed"), {
    target: { value: " ZR2-FAKE " },
  });
  expect(await screen.findByText(/Seed 31/)).toBeTruthy();
  expect(read).toHaveBeenCalledWith("ZR2-FAKE");
  const line = screen.getByText(/Seed 31/).textContent;
  expect(line).toContain("1 change from the base game");
  expect(line).toContain("2 pinned checks");
});

test("a share string with no seed says a new one is drawn", async () => {
  spyShare(null);
  show([]);
  fireEvent.click(radio(/From a share string or seed/));
  fireEvent.change(field("Share string or seed"), {
    target: { value: "ZR2-FAKE" },
  });
  expect(await screen.findByText(/A new seed is drawn/)).toBeTruthy();
});

test("a share string that can't be read says why and can't be created", async () => {
  vi.spyOn(commands, "shareSettings").mockResolvedValue({
    status: "error",
    error: "a share code got cut",
  });
  show([]);
  fireEvent.click(radio(/From a share string or seed/));
  fireEvent.change(field("Share string or seed"), {
    target: { value: "ZR2-FAKE" },
  });
  expect(await screen.findByText("a share code got cut")).toBeTruthy();
  expect(
    (
      screen.getByRole("button", {
        name: "Create playthrough",
      }) as HTMLButtonElement
    ).disabled,
  ).toBe(true);
});

test("Create from a share string makes the run, opens it, and generates its seed from the string", async () => {
  const made = spyCreate();
  spyShare();
  const generate = spyGenerate();
  show([]);
  fireEvent.click(radio(/From a share string or seed/));
  fireEvent.change(field("Share string or seed"), {
    target: { value: " ZR2-FAKE " },
  });
  await screen.findByText(/Seed 31/);
  create();
  await waitFor(() =>
    expect(generate).toHaveBeenCalledWith(
      "made-id",
      "ZR2-FAKE",
      expect.anything(),
    ),
  );
  expect(made).toHaveBeenCalled();
  expect(takeDraft).not.toHaveBeenCalled();
  expect(useRoute.getState()).toMatchObject({ tab: "Play", run: "made-id" });
});

test("Create from a seed number generates that seed on the defaults", async () => {
  spyCreate();
  const generate = spyGenerate();
  show([]);
  fireEvent.click(radio(/From a share string or seed/));
  fireEvent.change(field("Share string or seed"), {
    target: { value: " 12345 " },
  });
  expect(screen.getByText(/Seed 12345/)).toBeTruthy();
  create();
  await waitFor(() =>
    expect(generate).toHaveBeenCalledWith(
      "made-id",
      "12345",
      expect.anything(),
    ),
  );
});
