import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import {
  cleanup,
  fireEvent,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { commands, type RunRow } from "@/bindings";
import { ROUTE, useRoute } from "@/stores/route";
import { useSeeds } from "@/stores/seeds";
import { runRow, summary } from "@/test/fixtures";
import { showRun, TARGET } from "@/test/run-play";

// The AP client is not under test: it would listen on the window's events.
vi.mock("@/stores/ap", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@/stores/ap")>()),
  init: vi.fn(() => Promise.resolve()),
}));

beforeEach(() => {
  mockIPC(() => {});
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  clearMocks();
  useRoute.setState(ROUTE);
});

/** A run on Emu in `state`, with a seed once it has one. */
const run = (
  state: RunRow["state"],
  over: Partial<RunRow["run"]> = {},
): RunRow =>
  runRow(
    { id: "fake-run", name: "FakeRun", target: TARGET.name, ...over },
    { state, seed: state === "new" ? null : summary({ id: 4 }) },
  );

/** The card: the section the run's name heads. */
const hero = () =>
  within(
    screen.getByRole("heading", { name: "FakeRun" }).closest("section") ??
      document.body,
  );

const spyGenerate = () =>
  vi
    .spyOn(commands, "runGenerate")
    .mockResolvedValue({ status: "error", error: "FakeStop" });

/** Picks `item` from Generate's menu, and gives the dialog it opens. */
async function pick(item: string) {
  fireEvent.keyDown(
    hero().getByRole("button", { name: "More ways to generate" }),
    { key: "Enter" },
  );
  fireEvent.click(await screen.findByRole("menuitem", { name: item }));
  return within(await screen.findByRole("dialog"));
}

test("Generate makes a random seed: the hero has no seed box", async () => {
  const generate = spyGenerate();
  showRun(run("new"));
  expect(hero().queryByRole("textbox")).toBeNull();
  fireEvent.click(hero().getByRole("button", { name: "Generate" }));
  await waitFor(() =>
    expect(generate).toHaveBeenCalledWith("fake-run", null, expect.anything()),
  );
});

test("Generate with a seed… keeps digits only, and sends them", async () => {
  const generate = spyGenerate();
  showRun(run("new"));
  const dialog = await pick("Generate with a seed…");
  const box = dialog.getByRole("textbox", { name: "Seed" }) as HTMLInputElement;
  const go = dialog.getByRole("button", { name: "Generate" });
  expect(go.hasAttribute("disabled")).toBe(true);
  fireEvent.change(box, { target: { value: "12ab3" } });
  expect(box.value).toBe("123");
  fireEvent.click(go);
  await waitFor(() =>
    expect(generate).toHaveBeenCalledWith("fake-run", "123", expect.anything()),
  );
});

test("the dice roll a seed into the dialog's box", async () => {
  showRun(run("new"));
  const dialog = await pick("Generate with a seed…");
  fireEvent.click(dialog.getByRole("button", { name: /Roll/ }));
  expect(
    (dialog.getByRole("textbox", { name: "Seed" }) as HTMLInputElement).value,
  ).toMatch(/^\d+$/);
});

test("Paste a share code… generates from the whole code, and the run's draft is read again after", async () => {
  const generate = vi
    .spyOn(commands, "runGenerate")
    .mockResolvedValue({ status: "ok", data: run("ready").run });
  const draft = vi.spyOn(commands, "runDraft").mockResolvedValue({
    status: "ok",
    data: { settings: { x: true } } as never,
  });
  const { saveDraft } = showRun(run("new"));
  const dialog = await pick("Paste a share code…");
  const go = dialog.getByRole("button", { name: "Generate" });
  const box = dialog.getByRole("textbox", { name: "Share code" });
  fireEvent.change(box, { target: { value: "42" } });
  expect(go.hasAttribute("disabled")).toBe(true);
  fireEvent.change(box, { target: { value: " ZR2-FAKE " } });
  fireEvent.click(go);
  await waitFor(() =>
    expect(generate).toHaveBeenCalledWith(
      "fake-run",
      "ZR2-FAKE",
      expect.anything(),
    ),
  );
  await waitFor(() => expect(draft).toHaveBeenCalledWith("fake-run"));
  expect(saveDraft).not.toHaveBeenCalled();
});

test("a ready run's Generate again has no menu, and makes a random seed", async () => {
  const generate = spyGenerate();
  showRun(run("ready"));
  expect(
    hero().queryByRole("button", { name: "More ways to generate" }),
  ).toBeNull();
  fireEvent.click(hero().getByRole("button", { name: "Generate again" }));
  await waitFor(() =>
    expect(generate).toHaveBeenCalledWith("fake-run", null, expect.anything()),
  );
});

test("an Archipelago run generates from its file, with no menu", () => {
  showRun(run("new", { kind: { type: "ap", file: "/f.apznx" } }));
  expect(hero().getByRole("button", { name: "Generate" })).toBeTruthy();
  expect(
    hero().queryByRole("button", { name: "More ways to generate" }),
  ).toBeNull();
});

test("a playthrough's page lists its own steps, never another one's", () => {
  useSeeds.setPath("steps", {
    rows: [{ step: "dump", detail: "", started: 0, secs: null }],
    end: null,
    secs: 0,
    of: { run: "other-run" },
  });
  useSeeds.setPath("generating", true);
  const listed = () =>
    within(screen.getByRole("region", { name: "Settings" })).queryByRole(
      "list",
      { name: "Steps" },
    );
  showRun(run("new"));
  expect(listed()).toBeNull();
  cleanup();
  useSeeds.setPath("steps.of", { run: "fake-run" });
  showRun(run("new"));
  expect(listed()).toBeTruthy();
  useSeeds.setPath("generating", false);
});
