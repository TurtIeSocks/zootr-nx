import { cleanup, fireEvent, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { commands } from "@/bindings";
import { schema as defs, installed, show } from "@/test/settings-view";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const PAGES = ["General", "plando", "mods", "colors", "audio"];
const DEFAULTS = /New playthroughs start from these/;

test("each Randomizer and Cosmetics page of the defaults says whose it is", () => {
  for (const section of PAGES) {
    show({ defs, section });
    expect(screen.getByText("Defaults.")).toBeTruthy();
    expect(screen.getByText(DEFAULTS)).toBeTruthy();
    expect(
      screen.queryByRole("button", { name: "Copy to defaults" }),
    ).toBeNull();
    cleanup();
  }
});

test("a playthrough not started names itself and offers Copy to defaults", () => {
  for (const section of PAGES) {
    show({
      defs,
      section,
      seed: installed({}),
      state: "ready",
      run: { name: "Kakariko rush" },
    });
    expect(screen.getByText("Only Kakariko rush.")).toBeTruthy();
    expect(screen.getByText(/Your defaults stay as they are/)).toBeTruthy();
    expect(screen.queryByText(DEFAULTS)).toBeNull();
    expect(
      screen.getByRole("button", { name: "Copy to defaults" }),
    ).toBeTruthy();
    cleanup();
  }
});

test("Copy to defaults saves the run's draft to the config", async () => {
  const run = show({
    defs,
    seed: installed({ "open-forest": true }),
    state: "ready",
    settings: { "open-forest": true },
  });
  const setConfig = vi
    .spyOn(commands, "setConfig")
    .mockResolvedValue({ status: "ok", data: [] });
  fireEvent.click(screen.getByRole("button", { name: "Copy to defaults" }));
  await vi.waitFor(() =>
    expect(setConfig.mock.lastCall?.[0]).toMatchObject({
      settings: { "open-forest": true },
    }),
  );
  expect(run).not.toHaveBeenCalled();
  await screen.findByText("Copied");
});

test("a started playthrough's settings page is locked since its start", () => {
  show({
    defs,
    seed: installed({}),
    state: "started",
    run: { name: "Kakariko rush", started: Date.UTC(2026, 11, 6, 12) / 1000 },
  });
  expect(screen.getByText("Locked since Dec 6.")).toBeTruthy();
  expect(
    screen.getByText(/has started, so its seed can't change/),
  ).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Copy to defaults" })).toBeNull();
  expect(screen.getByTestId("locked-rows").hasAttribute("inert")).toBe(true);
});

test("Colors and Audio stay editable in a started playthrough", () => {
  for (const section of ["colors", "audio"]) {
    show({ defs, section, seed: installed({}), state: "started" });
    expect(screen.getByText(/Apply to This Run to use a change/)).toBeTruthy();
    expect(screen.queryByTestId("locked-rows")).toBeNull();
    cleanup();
  }
});

test("the app's own pages have no banner", () => {
  show({ defs, section: "settings" });
  expect(screen.queryByText("Defaults.")).toBeNull();
});

test("New playthrough with these opens the dialog on this playthrough", () => {
  show({ defs, seed: installed({}), state: "started" });
  fireEvent.click(
    screen.getByRole("button", { name: "New playthrough with these" }),
  );
  expect(
    screen
      .getByRole("radio", { name: /Another playthrough/ })
      .getAttribute("aria-checked"),
  ).toBe("true");
});
