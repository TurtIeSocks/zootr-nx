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
import type { Detected, Finding, Target } from "@/bindings";
import { Setup } from "@/features/onboarding/setup";
import { type FullConfig, full } from "@/lib/config";
import { useConfig } from "@/stores/config";
import { ROUTE, useRoute } from "@/stores/route";
import { useRuns } from "@/stores/runs";
import { useSeeds } from "@/stores/seeds";
import { openSetup, type SetupStep, useSetup } from "@/stores/setup";
import { useUi } from "@/stores/ui";
import { runRow, toggleDef } from "@/test/fixtures";

const setConfig = vi.fn(async (_config?: FullConfig) => ({
  status: "ok",
  data: [] as string[],
}));
const checkTarget = vi.fn(
  async (_target: unknown): Promise<{ status: string; data: Finding[] }> => ({
    status: "ok",
    data: [],
  }),
);
const detectTarget = vi.fn(
  async (_folder: string): Promise<{ status: string; data: Detected }> => ({
    status: "ok",
    data: { shape: null, target: BLANK },
  }),
);
const importTarget = vi.fn(
  async (_text: string): Promise<{ status: string; data: Target }> => ({
    status: "ok",
    data: { name: "FakeShared", app: "/s.app", mod_dir: "/s/mods" },
  }),
);
const runCreate = vi.fn(async (..._args: unknown[]) => ({
  status: "ok",
  data: runRow({ id: "made-id", name: "FakeMade" }).run,
}));
const dialog = { open: vi.fn(async () => "/games/FakeGame" as string | null) };

vi.mock("@tauri-apps/plugin-dialog", () => ({ open: () => dialog.open() }));
vi.mock("@/bindings", () => ({
  commands: {
    setConfig: (c: FullConfig) => setConfig(c),
    checkTarget: (t: unknown) => checkTarget(t),
    detectTarget: (f: string) => detectTarget(f),
    importTarget: (t: string) => importTarget(t),
    runCreate: (...a: unknown[]) => runCreate(...a),
    runs: () => Promise.resolve({ status: "ok", data: [] }),
  },
}));

/** How often the stepper's own component drew: it draws the request
 * provider around the steps, which a config change must leave alone. */
const drawn = vi.hoisted(() => ({ steppers: 0 }));
vi.mock("@/lib/request-provider", async (original) => {
  const real = await original<typeof import("@/lib/request-provider")>();
  return {
    ...real,
    RequestProvider: (
      props: React.ComponentProps<typeof real.RequestProvider>,
    ) => {
      drawn.steppers++;
      return real.RequestProvider(props);
    },
  };
});

const BLANK = { name: "FakeGame", app: "", mod_dir: "" };
const FOUND = {
  shape: "builds_patch_in",
  target: { name: "FakeGame", app: "/g/fakegame", mod_dir: "/g/mods/zootr" },
} as const;
const PASS: Finding[] = [
  { mark: "pass", text: "The app is there" },
  { mark: "info", text: "Playthroughs here share one save folder" },
];
const WARN: Finding[] = [{ mark: "warn", text: "Can't find the app at /g" }];

beforeEach(() => {
  useUi.setPath("welcome.done", false);
  useSetup.setState({ open: true, step: 0, firstRun: null });
  useConfig.setPath("schema", [toggleDef("a", { group: "General" })]);
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
  useRoute.setState(ROUTE);
  useRuns.setState({ rows: [], loaded: true });
  useSetup.setState({ open: undefined, step: 0, firstRun: null });
});

/** Starts the stepper with `config` and whether the dump is there. */
function show(config: Partial<FullConfig>, game: boolean, step = 0) {
  useConfig.setPath("config", full(config));
  useSeeds.setPath("status", { game, targets: [] });
  openSetup(step as SetupStep);
  render(<Setup />);
}

const button = (name: string | RegExp) =>
  screen.getByRole("button", { name }) as HTMLButtonElement;
/** Whether a button holds its click, as one that says why does. */
const held = (name: string) =>
  button(name).getAttribute("aria-disabled") === "true";
const type = (label: string, value: string) =>
  fireEvent.change(screen.getByLabelText(label), { target: { value } });

test("Next waits for the dump, then the icons are asked, Yes by default, and saved", async () => {
  show({}, false);
  expect(held("Next")).toBe(true);
  expect(screen.queryByRole("group", { name: "Game icons" })).toBeNull();
  fireEvent.focus(button("Next"));
  expect((await screen.findByRole("tooltip")).textContent).toBe(
    "Choose your game dump first",
  );

  act(() => {
    useConfig.setPath("config.game", "/oot.nup");
    useSeeds.setPath("status", { game: true, targets: [] });
  });
  expect(held("Next")).toBe(false);
  expect(
    screen.getByText(/doesn't include any of the game's art/),
  ).toBeTruthy();
  expect(button("Yes").getAttribute("aria-pressed")).toBe("true");
  fireEvent.click(button("Next"));
  await waitFor(() =>
    expect(setConfig).toHaveBeenCalledWith(
      expect.objectContaining({ game_assets: true }),
    ),
  );
  expect(await screen.findByText("Choose Your Game Folder")).toBeTruthy();
});

/** Sets the dump ready, as saving it in the first step does. */
const dumpReady = () =>
  act(() => {
    useConfig.setPath("config.game", "/oot.nup");
    useSeeds.setPath("status", { game: true, targets: [] });
  });

test("No saves the icons off, and Back keeps the answer", async () => {
  show({ game_assets: true }, false);
  dumpReady();
  fireEvent.click(button("No"));
  fireEvent.click(button("Next"));
  await screen.findByText("Fill It In Yourself");
  expect(setConfig).toHaveBeenCalledWith(
    expect.objectContaining({ game_assets: false }),
  );
  fireEvent.click(button("Back"));
  expect(button("No").getAttribute("aria-pressed")).toBe("true");
});

test("with a dump already set, the icons keep the answer it has", () => {
  show({ game: "/oot.nup", game_assets: true }, true);
  expect(button("Yes").getAttribute("aria-pressed")).toBe("true");
  cleanup();
  show({ game: "/oot.nup", game_assets: false }, true);
  expect(button("No").getAttribute("aria-pressed")).toBe("true");
});

test("Skip saves the icons answer and lands on the Playthroughs page", async () => {
  useRoute.setState({ tab: "Settings", section: "targets", run: "x" });
  show({}, false);
  dumpReady();
  fireEvent.click(button("Skip"));
  await waitFor(() => expect(useUi.getState().welcome.done).toBe(true));
  expect(setConfig).toHaveBeenCalledWith(
    expect.objectContaining({ game_assets: true }),
  );
  expect(useRoute.getState()).toMatchObject({ tab: "Play", run: null });
  expect(useSetup.getState().open).toBe(false);
});

test("Choose Your Game Folder fills the form from what the folder holds", async () => {
  detectTarget.mockResolvedValueOnce({ status: "ok", data: FOUND });
  show({ game: "/oot.nup" }, true, 1);
  fireEvent.click(button(/Choose Your Game Folder/));
  expect(
    ((await screen.findByLabelText("App")) as HTMLInputElement).value,
  ).toBe("/g/fakegame");
  expect(detectTarget).toHaveBeenCalledWith("/games/FakeGame");
  expect((screen.getByLabelText("Name") as HTMLInputElement).value).toBe(
    "FakeGame",
  );
  expect(screen.queryByText(/Couldn't tell what this folder holds/)).toBeNull();
});

test("a folder it can't tell leaves the fields blank and says so", async () => {
  show({ game: "/oot.nup" }, true, 1);
  fireEvent.click(button(/Choose Your Game Folder/));
  expect(
    await screen.findByText("Couldn't tell what this folder holds."),
  ).toBeTruthy();
  expect((screen.getByLabelText("App") as HTMLInputElement).value).toBe("");
  expect(held("Add and Check")).toBe(true);
});

test("Fill It In Yourself opens a blank form", () => {
  show({ game: "/oot.nup" }, true, 1);
  fireEvent.click(button(/Fill It In Yourself/));
  expect((screen.getByLabelText("Name") as HTMLInputElement).value).toBe("");
});

test("Open a Shared Target File reads a pasted target into the form", async () => {
  show({ game: "/oot.nup" }, true, 1);
  fireEvent.click(button(/Open a Shared Target File/));
  fireEvent.change(await screen.findByLabelText("Target"), {
    target: { value: '{"name":"FakeShared"}' },
  });
  fireEvent.click(button("Import"));
  await waitFor(() =>
    expect((screen.getByLabelText("App") as HTMLInputElement).value).toBe(
      "/s.app",
    ),
  );
  expect((screen.getByLabelText("Name") as HTMLInputElement).value).toBe(
    "FakeShared",
  );
});

test("a shared target that sets commands is held for a confirm before the form has it", async () => {
  importTarget.mockResolvedValueOnce({
    status: "ok",
    data: {
      name: "FakeShared",
      app: "/s.app",
      mod_dir: "/s/mods",
      rebuild: { command: ["make"], manifest: null },
    },
  });
  show({ game: "/oot.nup" }, true, 1);
  fireEvent.click(button(/Open a Shared Target File/));
  fireEvent.change(await screen.findByLabelText("Target"), {
    target: { value: '{"name":"FakeShared"}' },
  });
  fireEvent.click(button("Import"));
  expect(await screen.findByText("Rebuild Command")).toBeTruthy();
  // Not in the form yet, and nothing saved.
  expect(screen.queryByLabelText("App")).toBeNull();
  expect(setConfig).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("checkbox"));
  fireEvent.click(button("Add This Target"));
  await waitFor(() =>
    expect((screen.getByLabelText("App") as HTMLInputElement).value).toBe(
      "/s.app",
    ),
  );
  expect(setConfig).not.toHaveBeenCalled();
});

/** Picks the game folder and adds the target found there. */
async function addFound() {
  detectTarget.mockResolvedValueOnce({ status: "ok", data: FOUND });
  fireEvent.click(button(/Choose Your Game Folder/));
  await screen.findByLabelText("App");
}

test("Add and Check saves the target and lists the findings, and Next opens once they pass", async () => {
  checkTarget.mockResolvedValueOnce({ status: "ok", data: PASS });
  show({ game: "/oot.nup" }, true, 1);
  expect(held("Next")).toBe(true);
  await addFound();
  fireEvent.click(button("Add and Check"));
  const list = await screen.findByRole("list", { name: "Check" });
  expect(within(list).getAllByRole("listitem")).toHaveLength(2);
  expect(within(list).getByText(/share one save folder/)).toBeTruthy();
  expect(setConfig).toHaveBeenCalledWith(
    expect.objectContaining({
      picked: "FakeGame",
      targets: [expect.objectContaining({ mod_dir: "/g/mods/zootr" })],
    }),
  );
  expect(checkTarget).toHaveBeenCalledWith(
    expect.objectContaining({ name: "FakeGame" }),
  );
  expect(held("Next")).toBe(false);
});

test("a warning keeps Next off, and Skip Check saves the target and opens it", async () => {
  checkTarget.mockResolvedValueOnce({ status: "ok", data: WARN });
  show({ game: "/oot.nup" }, true, 1);
  await addFound();
  fireEvent.click(button("Add and Check"));
  await screen.findByText("Can't find the app at /g");
  expect(held("Next")).toBe(true);
  expect(button("Check Again")).toBeTruthy();

  fireEvent.click(button("Skip Check"));
  await waitFor(() => expect(held("Next")).toBe(false));
  expect(checkTarget).toHaveBeenCalledTimes(1);
  // Saved again in place of itself, not beside it.
  const saved = setConfig.mock.lastCall?.[0];
  expect(saved?.targets).toHaveLength(1);
});

test("Back keeps the form and what Check found", async () => {
  checkTarget.mockResolvedValueOnce({ status: "ok", data: PASS });
  show({ game: "/oot.nup" }, true, 1);
  await addFound();
  fireEvent.click(button("Add and Check"));
  await screen.findByRole("list", { name: "Check" });
  fireEvent.click(button("Next"));
  await screen.findByRole("button", { name: "Create" });
  fireEvent.click(button("Back"));
  expect(await screen.findByRole("list", { name: "Check" })).toBeTruthy();
  expect((screen.getByLabelText("App") as HTMLInputElement).value).toBe(
    "/g/fakegame",
  );
  expect(held("Next")).toBe(false);
});

test("editing the form drops what Check found, since it described the target before", async () => {
  checkTarget.mockResolvedValueOnce({ status: "ok", data: PASS });
  show({ game: "/oot.nup" }, true, 1);
  await addFound();
  fireEvent.click(button("Add and Check"));
  await screen.findByRole("list", { name: "Check" });
  type("App", "/other");
  expect(screen.queryByRole("list", { name: "Check" })).toBeNull();
});

test("a target saved before the stepper opened is enough for the step", () => {
  show(
    { game: "/oot.nup", targets: [{ name: "Emu", app: "/a", mod_dir: "/m" }] },
    true,
    1,
  );
  expect(held("Next")).toBe(false);
});

test("the first run has no Standard or Archipelago control, even beside other runs", () => {
  useRuns.setState({ rows: [runRow()], loaded: true });
  show(
    { game: "/oot.nup", targets: [{ name: "Emu", app: "/a", mod_dir: "/m" }] },
    true,
    2,
  );
  expect(screen.queryByRole("group", { name: "Kind" })).toBeNull();
  expect(screen.queryByRole("button", { name: "Archipelago" })).toBeNull();
  expect(screen.queryByRole("button", { name: "Standard" })).toBeNull();
  expect(screen.queryByRole("button", { name: "Next" })).toBeNull();
});

test("Create makes a Standard run on the target and opens its first Randomizer group", async () => {
  show(
    {
      game: "/oot.nup",
      picked: "Emu",
      targets: [{ name: "Emu", app: "/a", mod_dir: "/m" }],
    },
    true,
    2,
  );
  type("Name", " FakeName ");
  type("Description", "first");
  fireEvent.click(button("Create"));
  await waitFor(() => expect(useUi.getState().welcome.done).toBe(true));
  expect(runCreate).toHaveBeenCalledWith("Emu", "FakeName", "first", {
    type: "standard",
  });
  expect(useRoute.getState()).toMatchObject({
    tab: "Settings",
    section: "General",
    run: "made-id",
  });
  expect(useSetup.getState()).toMatchObject({
    open: false,
    firstRun: "made-id",
  });
});

test("a target added in the config leaves the stepper's own component alone", () => {
  show({}, false);
  const before = drawn.steppers;
  act(() => {
    useConfig.setPath("config.targets", [BLANK]);
  });
  expect(drawn.steppers).toBe(before);
});
