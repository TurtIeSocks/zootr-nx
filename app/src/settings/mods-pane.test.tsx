import { cleanup, fireEvent, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { commands } from "@/bindings";
import { installed, show } from "@/test/settings-view";

const MOD = { path: "/mods/top", on: true };

beforeEach(() => {
  vi.spyOn(commands, "modFiles").mockResolvedValue({
    status: "ok",
    data: { files: ["Tex/A.bntx.zs"], code: false },
  });
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const tab = () =>
  screen.getByRole("switch", { name: "In-Game Randomizer Tab" });

test("Outside a run the page is Global's: its mods, its tab switch, saved to the config", async () => {
  const setConfig = show({ section: "mods", config: { overlays: [MOD] } });
  expect(screen.getByRole("heading", { level: 1, name: "Mods" })).toBeTruthy();
  expect(screen.getByText(/New playthroughs start from these/)).toBeTruthy();
  expect(screen.getByText("top")).toBeTruthy();
  expect(tab().getAttribute("aria-checked")).toBe("true");
  fireEvent.click(tab());
  await vi.waitFor(() =>
    expect(setConfig.mock.lastCall?.[0]).toMatchObject({
      no_randomizer_tab: true,
    }),
  );
});

test("In a run the page is the run's: its draft's mods and tab switch, saved to the draft", async () => {
  const onChange = show({
    section: "mods",
    seed: installed({}),
    state: "ready",
    config: { overlays: [MOD], no_randomizer_tab: true },
  });
  expect(screen.queryByText(/New playthroughs start from these/)).toBeNull();
  expect(screen.getByText("top")).toBeTruthy();
  expect(tab().getAttribute("aria-checked")).toBe("false");
  fireEvent.click(tab());
  await vi.waitFor(() =>
    expect(onChange.mock.lastCall?.[0]).toMatchObject({
      no_randomizer_tab: false,
      overlays: [MOD],
    }),
  );
  fireEvent.click(screen.getByRole("switch", { name: "Use top" }));
  await vi.waitFor(() =>
    expect(onChange.mock.lastCall?.[0]).toMatchObject({
      overlays: [{ ...MOD, on: false }],
    }),
  );
});

test("The page reads top-down: colors and audio, the seed, the mods, the game, then what a mod can change", async () => {
  show({ section: "mods", config: { overlays: [MOD] } });
  await screen.findByText("1 file");
  const words = [
    "Your colors and audio",
    "The seed",
    "top",
    "The game",
    "What a mod can change",
    "In-Game Randomizer Tab",
  ].map((w) => screen.getByText(w));
  words.slice(1).forEach((word, i) => {
    const before = words[i] as HTMLElement;
    expect(
      before.compareDocumentPosition(word) & Node.DOCUMENT_POSITION_FOLLOWING,
    ).toBeTruthy();
  });
  expect(screen.getByRole("button", { name: /Add mod/ })).toBeTruthy();
});
