import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { PlandoCheck, PlandoOptions } from "@/bindings";
import { type FullConfig, full } from "@/lib/config";
import { LocationsPane } from "@/routes/settings/locations-pane";
import { useConfig } from "@/stores/config";
import { useSeeds } from "@/stores/seeds";

const setConfig = vi.fn((_c: FullConfig) =>
  Promise.resolve({ status: "ok", data: [] }),
);

const check = (
  name: string | null,
  area: string,
  needs: string | null = null,
): PlandoCheck => ({
  hash: name ?? "unnamed",
  area,
  place: name ?? "Unnamed",
  name,
  vanilla: "Blue Rupee",
  needs,
});

const OPTIONS: PlandoOptions = {
  checks: [
    check("KF Fake Chest", "Kokiri Forest"),
    check("KF Fake Pot", "Kokiri Forest"),
    check("LW Fake Target", "Lost Woods"),
    check("GC Fake Gift", "Goron City", "npc-gifts"),
    check(null, "Goron City"),
  ],
  items: [],
  outside: [],
  error: null,
};
const plandoOptions = vi.fn(async () => ({ status: "ok", data: OPTIONS }));

vi.mock("@/bindings", () => ({
  commands: {
    plandoOptions: () => plandoOptions(),
    setConfig: (c: FullConfig) => setConfig(c),
  },
}));

afterEach(() => {
  cleanup();
  setConfig.mockClear();
  plandoOptions.mockClear();
});

async function show(config: FullConfig) {
  useSeeds.setPath("status", { game: true, targets: [] });
  useConfig.setPath("schema", []);
  useConfig.setPath("config", config);
  render(<LocationsPane />);
  await screen.findByRole("button", { name: "Open all" });
  await waitFor(() => expect(plandoOptions).toHaveBeenCalled());
}

const saved = () => setConfig.mock.lastCall?.[0];
const included = () => screen.getByRole("list", { name: "Included" });
const excluded = () => screen.getByRole("list", { name: "Excluded" });
const open = () =>
  fireEvent.click(screen.getByRole("button", { name: "Open all" }));

test("the tree lists only the dealt, named checks, by area", async () => {
  await show(full({}));
  open();
  const tree = await screen.findByRole("list", { name: "Included" });
  expect(within(tree).getByText("Kokiri Forest")).toBeTruthy();
  expect(within(tree).getByText("KF Fake Pot")).toBeTruthy();
  expect(within(tree).getByText("LW Fake Target")).toBeTruthy();
  expect(within(tree).queryByText("GC Fake Gift")).toBeNull();
  expect(within(tree).queryByText("Goron City")).toBeNull();
  expect(within(tree).queryByText("Unnamed")).toBeNull();
});

test("clicking anywhere on a check's row moves it", async () => {
  await show(full({}));
  open();
  const row = within(included()).getByText("KF Fake Pot");
  fireEvent.click(row);
  await waitFor(() => expect(saved()?.exclude).toEqual(["KF Fake Pot"]));
});

test("a row excludes one check into the draft, sorted", async () => {
  await show(full({ exclude: ["LW Fake Target"] }));
  open();
  fireEvent.click(
    await screen.findByRole("button", { name: "Exclude KF Fake Pot" }),
  );
  await waitFor(() =>
    expect(saved()?.exclude).toEqual(["KF Fake Pot", "LW Fake Target"]),
  );
});

test("Exclude Visible takes only what the filter shows, Include Visible gives it back", async () => {
  await show(full({}));
  fireEvent.change(screen.getByLabelText("Filter checks"), {
    target: { value: "kokiri" },
  });
  const tree = await screen.findByRole("list", { name: "Included" });
  expect(within(tree).queryByText("LW Fake Target")).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Exclude Visible" }));
  await waitFor(() =>
    expect(saved()?.exclude).toEqual(["KF Fake Chest", "KF Fake Pot"]),
  );
});

test("excluded checks sit in their own column and come back with Include", async () => {
  await show(full({ exclude: ["KF Fake Chest", "KF Fake Pot"] }));
  open();
  expect(within(excluded()).getByText("KF Fake Chest")).toBeTruthy();
  expect(within(included()).queryByText("KF Fake Chest")).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Include KF Fake Pot" }));
  await waitFor(() => expect(saved()?.exclude).toEqual(["KF Fake Chest"]));
});

test("a name the settings don't deal stays on the list and is said", async () => {
  await show(full({ exclude: ["GC Fake Gift", "KF Fake Pot"] }));
  expect(await screen.findByText(/1 excluded check isn't dealt/)).toBeTruthy();
  expect(setConfig).not.toHaveBeenCalled();
});
