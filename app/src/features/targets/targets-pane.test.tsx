import {
  act,
  cleanup,
  fireEvent,
  render,
  renderHook,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { Build } from "@/bindings";
import {
  dropTargetsDraft,
  useTargetsEdited,
} from "@/features/targets/targets-cards";
import { TargetsPane } from "@/features/targets/targets-pane";
import { keep } from "@/lib/api";
import { type FullConfig, full } from "@/lib/config";
import { useConfig } from "@/stores/config";
import { useSeeds } from "@/stores/seeds";

const importTarget = vi.fn(
  (text: string): Promise<unknown> =>
    text.startsWith("{")
      ? Promise.resolve({
          status: "ok",
          data: { name: "FakeTarget", app: "/a", mod_dir: "/m" },
        })
      : Promise.resolve({ status: "error", error: 'unknown key "bad"' }),
);
const exportTarget = vi.fn((name: string) =>
  Promise.resolve({ status: "ok", data: `preset of ${name}` }),
);

const saveTarget = vi.fn((_name: string, _file: string) =>
  Promise.resolve({ status: "ok", data: null }),
);
const readTargetFile = vi.fn((_file: string) =>
  Promise.resolve({ status: "ok", data: '{"name":"FakeTarget"}' }),
);
const dialog = {
  save: vi.fn(async () => "/shared/FakeTarget.json" as string | null),
  open: vi.fn(async () => "/shared/FakeTarget.json" as string | null),
};
vi.mock("@tauri-apps/plugin-dialog", () => ({
  save: () => dialog.save(),
  open: () => dialog.open(),
}));

/** Answers a config save; tests that hold one set `hold`, and one that
 * moves a mod folder sets `notes` and what the config reads back. */
const saving = {
  hold: undefined as Promise<void> | undefined,
  notes: [] as string[],
  after: undefined as FullConfig | undefined,
};
const setConfig = vi.fn(async (_config?: FullConfig) => {
  await saving.hold;
  return { status: "ok", data: saving.notes };
});

const stopGenerate = vi.fn(async () => {});

const checkTarget = vi.fn(async (_target: unknown) => ({
  status: "ok",
  data: [
    { mark: "warn", text: "Can't find the app at /a" },
    { mark: "pass", text: "The mod folder can be written" },
    {
      mark: "info",
      text: "Playthroughs here share one save folder, swapped in and out",
    },
  ],
}));

vi.mock("@/bindings", () => ({
  commands: {
    stopGenerate: () => stopGenerate(),
    importTarget: (text: string) => importTarget(text),
    exportTarget: (name: string) => exportTarget(name),
    saveTarget: (name: string, file: string) => saveTarget(name, file),
    readTargetFile: (file: string) => readTargetFile(file),
    checkTarget: (t: unknown) => checkTarget(t),
    setConfig: (c: FullConfig) => setConfig(c),
    config: () => Promise.resolve({ status: "ok", data: saving.after }),
  },
}));

afterEach(() => {
  cleanup();
  dropTargetsDraft();
  vi.clearAllMocks();
  saving.hold = undefined;
  saving.notes = [];
  saving.after = undefined;
  useSeeds.setPath("status", { game: true, targets: [] });
});

const config = full({
  targets: [{ name: "FakeTarget", app: "/a", mod_dir: "/m" }],
});

function show() {
  useConfig.setPath("config", config);
  render(<TargetsPane />);
}

const button = (name: string) =>
  screen.getByRole("button", { name }) as HTMLButtonElement;

const nameField = () =>
  screen.getByDisplayValue(/^FakeTarget/) as HTMLInputElement;

/** Clicks the import dialog's own Import, apart from the one opening it. */
const submitImport = () =>
  fireEvent.click(
    within(screen.getByRole("dialog")).getByRole("button", { name: "Import" }),
  );

const rename = (value: string) =>
  fireEvent.change(nameField(), { target: { value } });

test("imports pasted text as a new draft with its name made unique", async () => {
  show();
  fireEvent.click(button("Import"));
  fireEvent.change(screen.getByLabelText("Target"), {
    target: { value: '{"name":"FakeTarget"}' },
  });
  submitImport();
  await waitFor(() => expect(screen.getByText("FakeTarget 2")).toBeTruthy());
});

test("an import that sets a rebuild command shows it and waits for a confirm, with developer tools off", async () => {
  importTarget.mockResolvedValueOnce({
    status: "ok",
    data: {
      name: "FakeShared",
      app: "/a",
      mod_dir: "/m",
      rebuild: { command: ["make"], manifest: null },
    },
  });
  show();
  fireEvent.click(button("Import"));
  fireEvent.change(screen.getByLabelText("Target"), {
    target: { value: '{"name":"FakeShared"}' },
  });
  submitImport();
  const dialog = within(await screen.findByRole("dialog"));
  expect(await dialog.findByText("Rebuild Command")).toBeTruthy();
  expect(screen.queryByDisplayValue("FakeShared")).toBeNull();
  fireEvent.click(dialog.getByRole("checkbox"));
  fireEvent.click(dialog.getByRole("button", { name: "Add This Target" }));
  await waitFor(() => expect(screen.getByText("FakeShared")).toBeTruthy());
});

test("an import error shows in the dialog and adds nothing", async () => {
  show();
  fireEvent.click(button("Import"));
  fireEvent.change(screen.getByLabelText("Target"), {
    target: { value: "nope" },
  });
  submitImport();
  await waitFor(() =>
    expect(screen.getByText(/unknown key "bad"/)).toBeTruthy(),
  );
  expect(screen.queryByText("FakeTarget 2")).toBeNull();
});

test("copy puts the saved target's export on the clipboard", async () => {
  const writeText = vi.fn(() => Promise.resolve());
  Object.assign(navigator, { clipboard: { writeText } });
  show();
  fireEvent.click(button("Copy FakeTarget"));
  await waitFor(() =>
    expect(writeText).toHaveBeenCalledWith("preset of FakeTarget"),
  );
});

test("a reload with the same targets keeps the form's edits, new ones reset it", () => {
  show();
  rename("FakeTarget edited");
  act(() => useConfig.setPath("config", keep(full({ ...config }))));
  expect(nameField().value).toBe("FakeTarget edited");
  act(() =>
    useConfig.setPath(
      "config",
      keep(
        full({ targets: [{ name: "FakeTarget", app: "/b", mod_dir: "/m" }] }),
      ),
    ),
  );
  expect(nameField().value).toBe("FakeTarget");
});

test("Save floats in a bar only while the targets have unsaved edits", () => {
  show();
  expect(screen.queryByRole("button", { name: "Save Targets" })).toBeNull();
  rename("FakeTarget edited");
  expect(screen.getByText("Unsaved changes to targets")).toBeTruthy();
  rename("FakeTarget");
  expect(screen.queryByRole("button", { name: "Save Targets" })).toBeNull();
});

test("Discard puts the saved targets back", () => {
  show();
  rename("FakeTarget edited");
  fireEvent.click(button("Discard"));
  expect(nameField().value).toBe("FakeTarget edited");
  fireEvent.click(button("Really discard?"));
  expect(nameField().value).toBe("FakeTarget");
  expect(screen.queryByRole("button", { name: "Discard" })).toBeNull();
});

test("Game Version saves the build the target runs, Either as none", async () => {
  show();
  const version = screen.getByLabelText("Game Version") as HTMLSelectElement;
  expect(version.value).toBe("");
  fireEvent.change(version, { target: { value: "1.0.0" } });
  expect(screen.getByText("FakeTarget (1.0.0)")).toBeTruthy();
  fireEvent.click(button("Save Targets"));
  await waitFor(() => expect(setConfig).toHaveBeenCalledTimes(1));
  expect(setConfig.mock.lastCall?.[0]?.targets[0]?.release).toBe("1.0.0");
});

test("an invalid draft says why in the bar", () => {
  show();
  rename("");
  fireEvent.click(button("Save Targets"));
  expect(screen.getByRole("alert")).toBeTruthy();
  expect(setConfig).not.toHaveBeenCalled();
});

test("a second Save while one runs is ignored, and the bar goes once saved", async () => {
  let finish = () => {};
  saving.hold = new Promise((resolve) => (finish = resolve));
  show();
  rename("FakeTarget edited");
  fireEvent.click(button("Save Targets"));
  fireEvent.click(button("Save Targets"));
  expect(setConfig).toHaveBeenCalledTimes(1);
  expect(button("Save Targets").disabled).toBe(true);
  await act(async () => finish());
  await waitFor(() =>
    expect(screen.queryByRole("button", { name: "Save Targets" })).toBeNull(),
  );
  expect(nameField().value).toBe("FakeTarget edited");
});

test("Download writes the saved target to the file picked", async () => {
  show();
  fireEvent.click(button("Download FakeTarget"));
  await waitFor(() =>
    expect(saveTarget).toHaveBeenCalledWith(
      "FakeTarget",
      "/shared/FakeTarget.json",
    ),
  );
});

test("Download does nothing when the picker is cancelled", async () => {
  dialog.save.mockResolvedValueOnce(null);
  show();
  fireEvent.click(button("Download FakeTarget"));
  await waitFor(() => expect(dialog.save).toHaveBeenCalled());
  expect(saveTarget).not.toHaveBeenCalled();
});

test("Import opens a file into the text box to check before importing", async () => {
  show();
  fireEvent.click(button("Import"));
  fireEvent.click(button("Open a File"));
  await waitFor(() =>
    expect((screen.getByLabelText("Target") as HTMLTextAreaElement).value).toBe(
      '{"name":"FakeTarget"}',
    ),
  );
  expect(readTargetFile).toHaveBeenCalledWith("/shared/FakeTarget.json");
});

test("a save that moves a mod folder says so, and shows the folder it saved", async () => {
  const moved = "/m/0400486024DEC000/zootr";
  const note = `FakeTarget: installs into ${moved}`;
  saving.notes = [note];
  saving.after = full({
    targets: [{ name: "FakeTarget", app: "/a", mod_dir: moved }],
  });
  show();
  rename("FakeTarget edited");
  fireEvent.click(button("Save Targets"));
  await waitFor(() => expect(screen.getByText(note)).toBeTruthy());
  expect(screen.getByDisplayValue(moved)).toBeTruthy();
});

/** Shows the pane with FakeTarget's game built as `build` says. */
function showBuilt(build: Build, running = false) {
  useSeeds.setPath("status", {
    game: true,
    targets: [{ name: "FakeTarget", app: true, mod_dir: true, running, build }],
  });
  show();
}

const stale =
  "FakeTarget needs a rebuild: its hook patch changed since the last build";

test("a stale build shows its badge, what's wrong and Rebuild", () => {
  showBuilt({ status: { kind: "stale" }, text: stale, command: true });
  expect(screen.getByText("Needs a Rebuild")).toBeTruthy();
  expect(screen.getByText(stale)).toBeTruthy();
  expect(button("Rebuild").disabled).toBe(false);
  expect(screen.queryByText(/Rebuild it by hand/)).toBeNull();
});

test("Rebuild waits while the target's game runs", () => {
  showBuilt({ status: { kind: "stale" }, text: stale, command: true }, true);
  expect(button("Rebuild").getAttribute("aria-disabled")).toBe("true");
});

test("a stale build with no command says to rebuild it by hand", () => {
  showBuilt({ status: { kind: "stale" }, text: stale, command: false });
  expect(screen.getByText(/Rebuild it by hand/)).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Rebuild" })).toBeNull();
});

test("a current build only shows its badge", () => {
  showBuilt({ status: { kind: "current" }, text: null, command: true });
  expect(screen.getByText("Build Current")).toBeTruthy();
  expect(screen.queryByText(stale)).toBeNull();
});

test("Stop shows while this target rebuilds and stops it", () => {
  useSeeds.setPath("generating", true);
  useSeeds.setPath("rebuilt", "FakeTarget");
  showBuilt({ status: { kind: "stale" }, text: stale, command: true });
  expect(button("Rebuild").disabled).toBe(true);
  fireEvent.click(button("Stop"));
  expect(stopGenerate).toHaveBeenCalledOnce();
  expect(button("Stopping").disabled).toBe(true);
});

test("a card shows five fields, the rest under a closed Advanced", () => {
  show();
  const advanced = screen.getByText("Advanced").closest("details");
  expect(advanced?.open).toBe(false);
  for (const label of [
    "Name",
    "App",
    "Game Version",
    "Mod Folder",
    "Save Folder (Optional)",
  ])
    expect(advanced?.contains(screen.getByLabelText(label))).toBe(false);
  expect(
    advanced?.contains(screen.getByLabelText("Launch Arguments (Optional)")),
  ).toBe(true);
  expect(screen.getByRole("button", { name: "About Targets" })).toBeTruthy();
  expect(screen.getByRole("button", { name: "About Mod Folder" })).toBeTruthy();
});

test("removing a card keeps each other card's own Advanced state", () => {
  useConfig.setPath(
    "config",
    full({
      targets: [
        { name: "FakeOpen", app: "/a", mod_dir: "/m", args: ["-x"] },
        { name: "FakeClosed", app: "/b", mod_dir: "/n" },
      ],
    }),
  );
  render(<TargetsPane />);
  fireEvent.click(button("Remove FakeOpen"));
  expect(screen.getByText("Advanced").closest("details")?.open).toBe(false);
});

test("a target using an advanced field or a variable opens both", () => {
  useConfig.setPath(
    "config",
    full({
      targets: [
        { name: "FakeTarget", app: "/a", mod_dir: "/m", env: ["S={bridge}"] },
      ],
    }),
  );
  render(<TargetsPane />);
  expect(screen.getByText("Advanced").closest("details")?.open).toBe(true);
  const variables = screen.getByText("Variables", { selector: "summary" });
  expect(variables.closest("details")?.open).toBe(true);
  expect(screen.getByText("{game}")).toBeTruthy();
});

test("scripted-play fields and their variables show only with developer tools", () => {
  const scripted = () => [
    screen.queryByLabelText("Harness Environment (Optional)"),
    screen.queryByLabelText("Control File (Optional)"),
    screen.queryByText("{save}"),
    screen.queryByText("{control}"),
  ];
  show();
  expect(scripted()).toEqual([null, null, null, null]);
  act(() => useConfig.setPath("config.dev_tools", true));
  expect(scripted().every(Boolean)).toBe(true);
});

test("the rebuild fields show only with developer tools, and a saved one survives hidden", async () => {
  const rebuild = () => [
    screen.queryByLabelText("Rebuild Command (Optional)"),
    screen.queryByLabelText("Patch List (Optional)"),
  ];
  useConfig.setPath(
    "config",
    full({
      targets: [
        {
          name: "FakeTarget",
          app: "/a",
          mod_dir: "/m",
          rebuild: { command: ["make"], manifest: "/p.txt" },
        },
      ],
    }),
  );
  render(<TargetsPane />);
  expect(rebuild()).toEqual([null, null]);
  expect(screen.getByText("Launch Arguments", { selector: "td" })).toBeTruthy();
  rename("FakeTarget2");
  fireEvent.click(button("Save Targets"));
  await waitFor(() => expect(setConfig).toHaveBeenCalled());
  expect(setConfig.mock.calls[0]?.[0]?.targets[0]?.rebuild).toEqual({
    command: ["make"],
    manifest: "/p.txt",
  });
  act(() => useConfig.setPath("config.dev_tools", true));
  expect(rebuild().every(Boolean)).toBe(true);
  expect(screen.getByText("Launch Arguments, Rebuild Command")).toBeTruthy();
});

test("each card's Copy, Download and Remove are named after its target", () => {
  useConfig.setPath(
    "config",
    full({
      targets: [
        { name: "FakeTarget", app: "/a", mod_dir: "/m" },
        { name: "FakeOther", app: "/b", mod_dir: "/n" },
      ],
    }),
  );
  render(<TargetsPane />);
  for (const verb of ["Copy", "Download", "Remove"]) {
    for (const name of ["FakeTarget", "FakeOther"]) {
      expect(button(`${verb} ${name}`)).toBeTruthy();
    }
  }
  fireEvent.click(button("Add a Target"));
  expect(button("Remove New Target")).toBeTruthy();
});

test("the draft outlives the page, and its dot's source follows it", () => {
  useConfig.setPath("config", config);
  const edited = renderHook(() => useTargetsEdited());
  const first = render(<TargetsPane />);
  expect(edited.result.current).toBe(false);
  rename("FakeTarget edited");
  expect(edited.result.current).toBe(true);
  first.unmount();
  expect(edited.result.current).toBe(true);
  render(<TargetsPane />);
  expect(nameField().value).toBe("FakeTarget edited");
  fireEvent.click(button("Discard"));
  fireEvent.click(button("Really discard?"));
  expect(nameField().value).toBe("FakeTarget");
  expect(edited.result.current).toBe(false);
});

test("Check lists what it found on the card's target, until the card changes", async () => {
  show();
  fireEvent.click(button("Check FakeTarget"));
  const list = await screen.findByRole("list", { name: "Check" });
  expect(checkTarget).toHaveBeenCalledWith(
    expect.objectContaining({ name: "FakeTarget", app: "/a", mod_dir: "/m" }),
  );
  const rows = within(list).getAllByRole("listitem");
  expect(rows.map((r) => r.textContent)).toEqual([
    "⚠️Can't find the app at /a",
    "✅The mod folder can be written",
    "ℹ️Playthroughs here share one save folder, swapped in and out",
  ]);
  expect(
    within(rows[0] as HTMLElement).getByRole("img", { name: "Warning" }),
  ).toBeTruthy();
  rename("FakeTarget edited");
  expect(screen.queryByRole("list", { name: "Check" })).toBeNull();
});

test("Check tests an unsaved card's draft as it stands", async () => {
  show();
  fireEvent.click(button("Add a Target"));
  fireEvent.click(button("Check New Target"));
  await waitFor(() =>
    expect(checkTarget).toHaveBeenCalledWith(
      expect.objectContaining({ name: "", app: "", mod_dir: "" }),
    ),
  );
});

test("the save notes go when the page does", async () => {
  const note = "FakeTarget: installs into /m/0400486024DEC000/zootr";
  saving.notes = [note];
  useConfig.setPath("config", config);
  const page = render(<TargetsPane />);
  rename("FakeTarget edited");
  fireEvent.click(button("Save Targets"));
  await waitFor(() => expect(screen.getByText(note)).toBeTruthy());
  page.unmount();
  render(<TargetsPane />);
  expect(screen.queryByText(note)).toBeNull();
});

test("why Save refused goes when the page does", () => {
  useConfig.setPath("config", config);
  const page = render(<TargetsPane />);
  rename("");
  fireEvent.click(button("Save Targets"));
  expect(screen.getByRole("alert")).toBeTruthy();
  page.unmount();
  render(<TargetsPane />);
  // The edit is still held, so the bar is back, without its old complaint.
  expect(screen.getByText("Unsaved changes to targets")).toBeTruthy();
  expect(screen.queryByRole("alert")).toBeNull();
});

test("a failed save's error is gone once a save goes through", async () => {
  show();
  setConfig.mockRejectedValueOnce(new Error("FakeDisk is full"));
  rename("FakeTarget edited");
  fireEvent.click(button("Save Targets"));
  await waitFor(() => expect(screen.getByRole("alert")).toBeTruthy());
  fireEvent.click(button("Save Targets"));
  await waitFor(() =>
    expect(screen.queryByRole("button", { name: "Save Targets" })).toBeNull(),
  );
  rename("FakeTarget edited again");
  expect(screen.getByText("Unsaved changes to targets")).toBeTruthy();
  expect(screen.queryByRole("alert")).toBeNull();
});
