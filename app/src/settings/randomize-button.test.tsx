import { cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { dropRoll } from "@/stores/roll-undo";
import { useSeeds } from "@/stores/seeds";
import { useUi } from "@/stores/ui";
import { installed, saved, show, toggle } from "@/test/settings-view";

afterEach(() => {
  cleanup();
  dropRoll();
  vi.restoreAllMocks();
  useUi.setPath("settings", { closed: [], reset: "defaults" });
});

const defs = [
  toggle("fake-a", "Fake A", { group: "Shuffles" }),
  toggle("fake-b", "Fake B", { group: "Shuffles" }),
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

test("Randomize waits while a seed is generating", () => {
  useSeeds.setPath("generating", true);
  show({ defs, section: "Shuffles" });
  const button = screen.getByRole("button", { name: "Randomize settings" });
  expect((button as HTMLButtonElement).disabled).toBe(true);
  useSeeds.setPath("generating", false);
});

test("a page outside logic and shuffles has no Randomize", () => {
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
      toggle("fake-a", "Fake A", { group: "Shuffles" }),
      toggle("fake-b", "Fake B", {
        group: "Shuffles",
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
