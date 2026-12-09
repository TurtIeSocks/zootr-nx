import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { commands, type DevSets } from "@/bindings";
import { SummedUp } from "@/map/summed";
import { useChecks } from "@/stores/checks";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const ok = <T,>(data: T) => Promise.resolve({ status: "ok" as const, data });

const SETS: DevSets = {
  sets: [
    [{ name: "Fake Hammer", count: 1 }],
    [
      { name: "Fake Bombs", count: 1 },
      { name: "Fake Key", count: 2 },
    ],
  ],
  more: 0,
  capped: false,
  seed: null,
  dealt: true,
  in_logic: null,
};

function draw(sets: Partial<DevSets>, hash = "42") {
  const ask = vi
    .spyOn(commands, "devCheckSets")
    .mockImplementation(() => ok({ ...SETS, ...sets }));
  render(<SummedUp hash={hash} version={3} />);
  return ask;
}

test("each set lists its items, a count past one, cheapest first", async () => {
  const ask = draw({});
  expect(await screen.findByText("Fake Hammer")).toBeTruthy();
  expect(ask).toHaveBeenCalledWith("42", null);
  const sets = screen.getAllByRole("listitem");
  expect(sets.map((s) => s.textContent)).toEqual([
    "Fake Hammer",
    "Fake BombsFake Key ×2",
  ]);
  expect(
    screen.getByText(
      "The cheapest sets the search found, not a proven minimum. For a seed with every shuffle on.",
    ),
  ).toBeTruthy();
  expect(screen.queryByText(/Status/)).toBeNull();
});

test("the sets are for the open run's seed", async () => {
  useChecks.setState({ id: 9 });
  const ask = draw({});
  await screen.findByText("Fake Hammer");
  expect(ask).toHaveBeenCalledWith("42", 9);
  useChecks.setState({ id: null });
});

test("it says it's summing up until the search answers", () => {
  vi.spyOn(commands, "devCheckSets").mockImplementation(
    () => new Promise(() => {}),
  );
  render(<SummedUp hash="42" version={3} />);
  expect(screen.getByText("Summing up…")).toBeTruthy();
});

test("the sets past the shown ones are counted, at least that many when the search cut them", async () => {
  draw({ more: 3 });
  expect(await screen.findByText("and 3 more")).toBeTruthy();
  cleanup();
  draw({ more: 8, capped: true });
  expect(await screen.findByText("and at least 8 more")).toBeTruthy();
});

test("an installed seed says whether it has the check in logic", async () => {
  const seed = { id: 12, name: "Fake Run" };
  draw({ seed, in_logic: true });
  expect(await screen.findByText("In logic")).toBeTruthy();
  expect(screen.getByText(/For seed 12, Fake Run's settings\./)).toBeTruthy();
  cleanup();
  draw({ seed: { id: 12, name: "" }, in_logic: false });
  expect(await screen.findByText("Out of logic")).toBeTruthy();
  expect(screen.getByText("on seed 12", { exact: false })).toBeTruthy();
  cleanup();
  draw({ seed, in_logic: false, dealt: false, sets: [] });
  expect(
    await screen.findByText("seed 12, Fake Run doesn't deal it: no sets."),
  ).toBeTruthy();
  expect(screen.queryByText(/Status/)).toBeNull();
  expect(screen.queryByText("No items get it.")).toBeNull();
});

test("no set, or the empty one, says so", async () => {
  draw({ sets: [] });
  expect(await screen.findByText("No items get it.")).toBeTruthy();
  cleanup();
  draw({ sets: [[]] });
  expect(
    await screen.findByText("Nothing: what Link starts with gets it."),
  ).toBeTruthy();
  cleanup();
  draw({ sets: [], dealt: false });
  expect(
    await screen.findByText("Not dealt, even with every shuffle on: no sets."),
  ).toBeTruthy();
});
