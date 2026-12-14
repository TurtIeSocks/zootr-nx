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
import { commands, type RunRow } from "@/bindings";
import { PlaythroughRow } from "@/routes/playthroughs/playthrough-row";
import { useChecks } from "@/stores/checks";
import { useConfig } from "@/stores/config";
import { useRuns } from "@/stores/runs";
import { useSeeds } from "@/stores/seeds";
import { runRow, summary } from "@/test/fixtures";

beforeEach(() => {
  mockIPC(() => {});
  useConfig.setPath("config.targets", [
    { name: "Emu", app: "/a", mod_dir: "/m" },
  ]);
  useSeeds.setPath("status", { game: true, targets: [] });
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  clearMocks();
});

/** A run called `Gauntlet` in `state`, with a seed once it has one. */
const run = (state: RunRow["state"]): RunRow =>
  runRow(
    { id: "g", name: "Gauntlet", note: "old note", target: "Emu" },
    {
      state,
      seed: state === "new" ? null : summary({ id: 4, share: "ZR2-WHOLE" }),
    },
  );

const show = (row: RunRow) => {
  useRuns.setState({ rows: [row], loaded: true });
  return render(<PlaythroughRow id={row.run.id} showTarget={false} />);
};

const trigger = () =>
  screen.getByRole("button", {
    name: "Gauntlet menu",
    hidden: true,
  }) as HTMLButtonElement;

/** What a click does to a Radix menu's trigger: it opens on the press. */
const press = (el: Element) => {
  fireEvent.pointerDown(el, {
    button: 0,
    ctrlKey: false,
    pointerType: "mouse",
  });
  fireEvent.pointerUp(el, { button: 0, pointerType: "mouse" });
  fireEvent.click(el);
};

const items = async () =>
  (await screen.findAllByRole("menuitem")).map((i) => i.textContent);

test("the trigger never moves when pressed: no translate for the press to replace", () => {
  show(run("started"));
  // A button's pressed state sets its own translate-y, which would replace
  // a -translate-y-1/2 that centers it and drop it half its height.
  expect(trigger().className).not.toMatch(/(^|\s)-?translate-/);
  expect(trigger().className).toMatch(/inset-y-0/);
  expect(trigger().className).toMatch(/my-auto/);
});

test("one click opens the menu, and the click that follows leaves it open", async () => {
  show(run("started"));
  press(trigger());
  expect(await screen.findByRole("menu")).toBeTruthy();
  expect(trigger().getAttribute("aria-expanded")).toBe("true");
});

test("hovering the row and the tracker changing keep the same trigger", async () => {
  show(run("started"));
  const before = trigger();
  fireEvent.mouseEnter(screen.getByRole("article"));
  act(() => useChecks.setState({ id: 4, done: 3, total: 9 }));
  expect(trigger()).toBe(before);
  press(before);
  await screen.findByRole("menu");
  act(() => useChecks.setState({ id: 4, done: 4, total: 9 }));
  expect(screen.getByRole("menu")).toBeTruthy();
});

test("a started run's menu: Continue, Share, Edit, Change seed, Restore a save, Delete", async () => {
  show(run("started"));
  press(trigger());
  expect(await items()).toEqual([
    "Continue",
    "Share",
    "Edit…",
    "Change seed…",
    "Restore a save…",
    "Delete…",
  ]);
});

test("a ready run's first item is Play, and a run with no seed has neither it nor Change seed", async () => {
  show(run("ready"));
  press(trigger());
  expect((await items())[0]).toBe("Play");
  cleanup();
  show(run("new"));
  press(trigger());
  expect(await items()).toEqual(["Share", "Edit…", "Delete…"]);
});

test("Continue launches the run", async () => {
  const launch = vi
    .spyOn(commands, "runLaunch")
    .mockResolvedValue({ status: "error", error: "FakeStop" });
  vi.spyOn(commands, "runs").mockResolvedValue({ status: "ok", data: [] });
  show(run("started"));
  press(trigger());
  fireEvent.click(await screen.findByRole("menuitem", { name: "Continue" }));
  await waitFor(() =>
    expect(launch).toHaveBeenCalledWith("g", expect.anything()),
  );
});

test("Share opens a submenu with every way to share", async () => {
  show(run("started"));
  press(trigger());
  const share = await screen.findByRole("menuitem", { name: "Share" });
  fireEvent.keyDown(share, { key: "ArrowRight" });
  const sub = await screen.findByRole("menuitem", { name: /^Share string/ });
  expect(sub).toBeTruthy();
  const submenu = screen.getAllByRole("menu").at(-1) as HTMLElement;
  const names = within(submenu)
    .getAllByRole("menuitem")
    .map((i) => i.textContent);
  expect(names).toEqual([
    "Share string",
    "Seed",
    "Settings",
    "Everything",
    "Mod",
    "Save",
    "Spoiler",
  ]);
});

test("Edit changes the name and the note, and keeps the target", async () => {
  const update = vi.spyOn(commands, "runUpdate").mockResolvedValue({
    status: "ok",
    data: run("started").run,
  });
  vi.spyOn(commands, "runs").mockResolvedValue({ status: "ok", data: [] });
  show(run("started"));
  press(trigger());
  fireEvent.click(await screen.findByRole("menuitem", { name: "Edit…" }));
  const dialog = within(await screen.findByRole("dialog", { name: "Edit" }));
  fireEvent.change(dialog.getByRole("textbox", { name: "Name" }), {
    target: { value: " Renamed " },
  });
  fireEvent.change(dialog.getByRole("textbox", { name: "Description" }), {
    target: { value: "new note" },
  });
  fireEvent.click(dialog.getByRole("button", { name: "Save" }));
  await waitFor(() =>
    expect(update).toHaveBeenCalledWith(
      "g",
      "Renamed",
      "new note",
      "Emu",
      null,
    ),
  );
});

test("Change seed opens its dialog", async () => {
  show(run("ready"));
  press(trigger());
  fireEvent.click(
    await screen.findByRole("menuitem", { name: "Change seed…" }),
  );
  expect(
    await screen.findByRole("dialog", { name: "Change seed" }),
  ).toBeTruthy();
});

test("a Home row reads its run's draft only once Play is clicked", async () => {
  const draft = vi
    .spyOn(commands, "runDraft")
    .mockResolvedValue({ status: "error", error: "unread" } as never);
  show(run("ready"));
  press(trigger());
  await screen.findByRole("menuitem", { name: "Play" });
  expect(draft).not.toHaveBeenCalled();
});
