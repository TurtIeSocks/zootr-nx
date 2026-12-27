import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { commands } from "@/bindings";
import { RequestProvider } from "@/lib/request-provider";
import { ScopeContext } from "@/lib/scope";
import { RandomizeButton } from "@/routes/settings/randomize-button";
import { useConfig } from "@/stores/config";
import { forgetDraft, useRunDrafts } from "@/stores/draft";
import { dropRoll } from "@/stores/roll-undo";
import { useRoute } from "@/stores/route";
import { useSeeds } from "@/stores/seeds";
import { useUi } from "@/stores/ui";
import { choice, installed, saved, show, toggle } from "@/test/settings-view";

afterEach(() => {
  cleanup();
  dropRoll();
  vi.restoreAllMocks();
  useUi.setPath("settings", { closed: [], reset: "defaults", picks: {} });
});

const defs = [
  toggle("fake-a", "Fake A", { group: "Shuffles", rolled: true }),
  toggle("fake-b", "Fake B", { group: "Shuffles", rolled: true }),
];

test("Randomize rolls the page's settings and Undo puts them back", async () => {
  vi.spyOn(Math, "random").mockReturnValue(0.1);
  const onChange = show({ defs, section: "Shuffles", settings: {} });
  fireEvent.click(screen.getByRole("button", { name: "Randomize settings" }));
  await waitFor(() =>
    expect(saved(onChange)).toEqual({ "fake-a": true, "fake-b": true }),
  );
  fireEvent.click(await screen.findByRole("button", { name: "Undo" }));
  await waitFor(() => expect(saved(onChange)).toEqual({}));
  expect(screen.queryByRole("button", { name: "Undo" })).toBeNull();
});

test("a pick Randomize rolls over is kept for All", async () => {
  // Rolls the first option, the default.
  vi.spyOn(Math, "random").mockReturnValue(0);
  const fake = choice("fake-c", "Fake C", ["Off", "Some", "Lots"]);
  show({
    defs: [{ ...fake, group: "Shuffles", rolled: true }],
    section: "Shuffles",
    settings: { "fake-c": "lots" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Randomize settings" }));
  await waitFor(() =>
    expect(useUi.getState().settings.picks).toEqual({ "fake-c": "lots" }),
  );
});

test("Randomize waits while a seed is generating", () => {
  useSeeds.setPath("generating", true);
  show({ defs, section: "Shuffles" });
  const button = screen.getByRole("button", { name: "Randomize settings" });
  expect((button as HTMLButtonElement).disabled).toBe(true);
  useSeeds.setPath("generating", false);
});

test("a page with nothing it rolls has no Randomize", () => {
  show({
    defs: [toggle("fake-a", "Fake A", { group: "Enhancements" })],
    section: "Enhancements",
  });
  expect(
    screen.queryByRole("button", { name: "Randomize settings" }),
  ).toBeNull();
});

test("in an Archipelago run, a setting the world leaves out stays put", async () => {
  vi.spyOn(Math, "random").mockReturnValue(0.1);
  const onChange = show({
    defs: [
      toggle("fake-a", "Fake A", { group: "Shuffles", rolled: true }),
      toggle("fake-b", "Fake B", {
        group: "Shuffles",
        rolled: true,
        archipelago: { ap: "later", why: "the item pool" },
      }),
    ],
    section: "Shuffles",
    seed: installed({}),
    run: { kind: { type: "ap", file: "" } },
  });
  fireEvent.click(screen.getByRole("button", { name: "Randomize settings" }));
  await waitFor(() => expect(saved(onChange)).toEqual({ "fake-a": true }));
});

test("Randomize alone in a run loads the run's draft and rolls from it", async () => {
  vi.spyOn(Math, "random").mockReturnValue(0.1);
  forgetDraft("r1");
  useRoute.setPath("run", "r1");
  useConfig.setPath("schema", [
    toggle("fake-a", "Fake A", { group: "Shuffles", rolled: true }),
  ]);
  const read = vi.spyOn(commands, "runDraft").mockResolvedValue({
    status: "ok",
    data: { settings: { "fake-b": true } },
  });
  const save = vi
    .spyOn(commands, "runSaveDraft")
    .mockResolvedValue({ status: "ok", data: null });
  render(
    <RequestProvider>
      <ScopeContext.Provider value={{ Run: "r1" }}>
        <RandomizeButton />
      </ScopeContext.Provider>
    </RequestProvider>,
  );
  await waitFor(() =>
    expect(useRunDrafts.getState().drafts.r1?.settings).toEqual({
      "fake-b": true,
    }),
  );
  expect(read).toHaveBeenCalledWith("r1");
  fireEvent.click(screen.getByRole("button", { name: "Randomize settings" }));
  await waitFor(() => expect(save).toHaveBeenCalled());
  const draft = save.mock.calls[0]?.[1] as {
    settings: Record<string, boolean>;
  };
  expect(draft.settings["fake-b"]).toBe(true);
  forgetDraft("r1");
});
