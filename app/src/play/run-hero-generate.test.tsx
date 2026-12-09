import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import {
  act,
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
import { useUi } from "@/stores/ui";
import { runRow, summary } from "@/test/fixtures";
import { showRun, TARGET } from "@/test/run-play";

// The AP client is not under test: it would listen on the window's events.
vi.mock("@/stores/ap", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@/stores/ap")>()),
  init: vi.fn(() => Promise.resolve()),
}));

beforeEach(() => {
  mockIPC(() => {});
  useUi.setPath("newSeed.seed", "");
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
const seedBox = () => hero().queryByRole("textbox", { name: "Seed" });
const names = () =>
  hero()
    .getAllByRole("button")
    .map((b) => b.getAttribute("aria-label") ?? b.textContent);

const spyGenerate = () =>
  vi
    .spyOn(commands, "runGenerate")
    .mockResolvedValue({ status: "error", error: "FakeStop" });

test("a new run's card has the seed box and Generate, and no Play", () => {
  showRun(run("new"));
  expect(seedBox()).toBeTruthy();
  expect(hero().getByRole("button", { name: "Generate" })).toBeTruthy();
  expect(hero().queryByRole("button", { name: "Play" })).toBeNull();
});

test("a ready run's card has the seed box, Generate Again and Play", () => {
  showRun(run("ready"));
  expect(seedBox()).toBeTruthy();
  expect(hero().getByRole("button", { name: "Generate Again" })).toBeTruthy();
  expect(hero().getByRole("button", { name: "Play" })).toBeTruthy();
  expect(names().indexOf("Play")).toBeGreaterThan(
    names().indexOf("Generate Again"),
  );
});

test("a started run's card has Play alone", () => {
  showRun(run("started"));
  expect(seedBox()).toBeNull();
  expect(hero().queryByRole("button", { name: /Generate/ })).toBeNull();
  expect(hero().getByRole("button", { name: "Play" })).toBeTruthy();
});

test("an Archipelago run has no seed to type", () => {
  showRun(run("new", { kind: { type: "ap", file: "/f.apznx" } }));
  expect(seedBox()).toBeNull();
  expect(hero().getByRole("button", { name: "Generate" })).toBeTruthy();
});

test("the seed typed on the card keeps digits only, and Generate sends it", async () => {
  const generate = spyGenerate();
  showRun(run("new"));
  fireEvent.change(seedBox() as HTMLElement, { target: { value: "12ab3" } });
  expect((seedBox() as HTMLInputElement).value).toBe("123");
  fireEvent.click(hero().getByRole("button", { name: "Generate" }));
  await waitFor(() =>
    expect(generate).toHaveBeenCalledWith("fake-run", "123", expect.anything()),
  );
});

test("the dice roll a seed into the card's box", () => {
  showRun(run("new"));
  fireEvent.click(hero().getByRole("button", { name: /Roll/ }));
  expect((seedBox() as HTMLInputElement).value).toMatch(/^\d+$/);
});

test("Generate Again sends the typed seed on a ready run", async () => {
  const generate = spyGenerate();
  showRun(run("ready"));
  fireEvent.change(seedBox() as HTMLElement, { target: { value: "7" } });
  fireEvent.click(hero().getByRole("button", { name: "Generate Again" }));
  await waitFor(() =>
    expect(generate).toHaveBeenCalledWith("fake-run", "7", expect.anything()),
  );
});

test("⌘↵ in the seed box generates, and Enter alone does not", async () => {
  const generate = spyGenerate();
  showRun(run("new"));
  fireEvent.keyDown(seedBox() as HTMLElement, { key: "Enter" });
  expect(generate).not.toHaveBeenCalled();
  fireEvent.keyDown(seedBox() as HTMLElement, { key: "Enter", metaKey: true });
  await waitFor(() =>
    expect(generate).toHaveBeenCalledWith("fake-run", null, expect.anything()),
  );
});

test("⌘↵ on a started run generates nothing", async () => {
  const generate = spyGenerate();
  showRun(run("started"));
  fireEvent.keyDown(hero().getByRole("button", { name: "Play" }), {
    key: "Enter",
    metaKey: true,
  });
  await act(async () => {});
  expect(generate).not.toHaveBeenCalled();
  expect(useSeeds.getState().busy).toBe(false);
});

test("the step list counts as on screen only while the Build folder shows, so the toasts follow", () => {
  showRun(run("new"));
  expect(useSeeds.getState().listed.standard).toBe(1);
  fireEvent.mouseDown(screen.getByRole("tab", { name: /^Favorites/ }));
  expect(useSeeds.getState().listed.standard).toBe(0);
  // Generate stays on the card, whichever folder is open.
  expect(hero().getByRole("button", { name: "Generate" })).toBeTruthy();
});
