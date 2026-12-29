import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  within,
} from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { Spoiler, Spot } from "@/bindings";
import { oldSeed, seed } from "@/routes/spoiler/fixture";
import { SpoilerSheet } from "@/routes/spoiler/spoiler-sheet";
import { useUi } from "@/stores/ui";
import { virtual } from "@/test/virtual";

const backend = {
  spoiler: seed() as Spoiler,
  /** Answers a load by hand instead, when set. */
  load: undefined as ((id: number) => Promise<Spoiler>) | undefined,
};

vi.mock("@/bindings", () => ({
  commands: {
    spoiler: async (id: number) => ({
      status: "ok",
      data: backend.load ? await backend.load(id) : backend.spoiler,
    }),
  },
}));

afterEach(() => {
  cleanup();
  backend.spoiler = seed();
  backend.load = undefined;
});

/** A seed's spoiler body, for a seed that isn't the installed one. */
function open(spoiler = seed()) {
  backend.spoiler = spoiler;
  return within(render(<SpoilerSheet id={7} />, virtual).container);
}

const tab = (name: string) => screen.getByRole("button", { name });
const detail = () =>
  within(screen.getByRole("region", { name: "Check detail" }));

test("while the spoiler loads, the panel says so", async () => {
  let finish: (s: Spoiler) => void = () => {};
  backend.load = () => new Promise((resolve) => (finish = resolve));
  const sheet = open();
  expect(sheet.getByText("Loading…")).toBeTruthy();
  await act(async () => finish(seed()));
  expect(await sheet.findByText("Round 4")).toBeTruthy();
  expect(sheet.queryByText("Loading…")).toBeNull();
});

test("Spheres shows a column a round, and picking a card links its rule", async () => {
  const sheet = open();
  await sheet.findByText("Round 4");
  const round2 = within(sheet.getByRole("list", { name: "Round 2" }));
  expect(round2.getByText("Beat King Dodongo")).toBeTruthy();
  expect(sheet.queryByText("Green Rupee")).toBeNull();
  fireEvent.click(round2.getByRole("button", { name: /Bomb Bag/ }));
  expect(detail().getByText(/Dodongo's Cavern · Map/)).toBeTruthy();
  const link = detail().getByRole("button", {
    name: "Fairy Slingshot (round 1)",
  });
  expect(
    detail().getByRole("button", { name: "Megaton Hammer (round 4)" }),
  ).toBeTruthy();
  fireEvent.click(link);
  expect(detail().getByText(/Kokiri Forest · Mido's House/)).toBeTruthy();
  expect(detail().getByText("always")).toBeTruthy();
});

test("a picked card makes the cards giving what it needs glow", async () => {
  const sheet = open();
  const round = async (n: number) =>
    within(await sheet.findByRole("list", { name: `Round ${n}` }));
  const card = async (n: number, name: RegExp) =>
    (await round(n)).getByRole("button", { name });
  const glows = (el: HTMLElement) => el.getAttribute("data-glow");
  fireEvent.click(await card(2, /Bomb Bag/));
  // Slingshot and (Hammer or Bomb Bag): the hammer is one option.
  expect(glows(await card(1, /Fairy Slingshot ?\(needed\)/))).toBe("all");
  const hammer = await card(4, /Megaton Hammer ?\(one option\)/);
  expect(glows(hammer)).toBe("any");
  expect(hammer.className).toContain("data-[glow=any]:border-dashed");
  expect(glows(await card(1, /Fairy Bow/))).toBeNull();
  expect(glows(await card(2, /Bomb Bag/))).toBeNull();
  // Another pick moves the glow, and what it unlocks glows blue.
  fireEvent.click(await card(4, /Megaton Hammer/));
  expect(glows(await card(1, /Fairy Slingshot/))).toBeNull();
  expect(glows(await card(2, /Bomb Bag ?\(unlocked\)/))).toBe("unlocked");
});

test("a picked card makes a Start item it needs glow", async () => {
  const spoiler = seed();
  spoiler.spots[1] = {
    ...(spoiler.spots[1] as Spot),
    need: "Item_H",
    need_items: ["Item_H"],
  };
  const sheet = open(spoiler);
  const round3 = within(await sheet.findByRole("list", { name: "Round 3" }));
  const ocarina = () =>
    within(sheet.getByRole("list", { name: "Start" }))
      .getByText("Fairy Ocarina")
      .closest("li") as HTMLElement;
  expect(ocarina().getAttribute("data-glow")).toBeNull();
  fireEvent.click(round3.getByRole("button", { name: /Zelda's Lullaby/ }));
  expect(ocarina().getAttribute("data-glow")).toBe("all");
  expect(within(ocarina()).getByText("(needed)")).toBeTruthy();
});

test("pressing the picked card again clears the pick and its glow", async () => {
  const sheet = open();
  const round2 = within(await sheet.findByRole("list", { name: "Round 2" }));
  const bag = () => round2.getByRole("button", { name: /Bomb Bag/ });
  fireEvent.click(bag());
  expect(bag().getAttribute("aria-pressed")).toBe("true");
  expect(screen.getByRole("region", { name: "Check detail" })).toBeTruthy();
  fireEvent.click(bag());
  expect(bag().getAttribute("aria-pressed")).toBe("false");
  expect(screen.queryByRole("region", { name: "Check detail" })).toBeNull();
  expect(sheet.queryAllByText(/\(needed\)/)).toHaveLength(0);
});

test("Spheres starts with what Link has before round 1", async () => {
  const sheet = open();
  const start = within(await sheet.findByRole("list", { name: "Start" }));
  expect(start.getByText("Fairy Ocarina")).toBeTruthy();
  expect(start.getByText("Open Forest")).toBeTruthy();
});

test("a Start item names the checks and the list it came from", async () => {
  const spoiler = seed();
  spoiler.start.items.push(
    { item: "Item_D", name: "Megaton Hammer", count: 2, from: ["6"] },
    { item: "Item_E", name: "Boomerang", count: 1, via: "Starting inventory" },
  );
  const sheet = open(spoiler);
  const start = within(await sheet.findByRole("list", { name: "Start" }));
  const item = (name: string) =>
    within(start.getByText(name).closest("li") as HTMLElement);
  expect(item("Megaton Hammer").getByText("Lost Woods · Bridge")).toBeTruthy();
  expect(item("Boomerang").getByText("Starting inventory")).toBeTruthy();
  // A seed from before they were kept shows the item alone.
  expect(item("Fairy Ocarina").queryByText(/·/)).toBeNull();
});

test("a seed from before the start was kept has no Start column", async () => {
  const sheet = open({ ...seed(), start: { items: [], settings: [] } });
  await sheet.findByText("Round 4");
  expect(sheet.queryByRole("list", { name: "Start" })).toBeNull();
});

test("Spheres keeps only the Way of the Hero with the toggle on", async () => {
  const sheet = open();
  await sheet.findByText("Round 4");
  fireEvent.click(
    sheet.getByRole("checkbox", { name: "Way of the Hero Only" }),
  );
  expect(sheet.queryByText("Round 4")).toBeNull();
  expect(sheet.queryByText("Fairy Bow")).toBeNull();
  expect(sheet.queryByText("Beat King Dodongo")).toBeNull();
  expect(sheet.getByText("Fairy Slingshot")).toBeTruthy();
});

test("Way of the Hero lists its checks by area with their rounds", async () => {
  const sheet = open();
  await sheet.findByText("Round 4");
  fireEvent.click(tab("Way of the Hero"));
  const castle = within(sheet.getByRole("list", { name: "Hyrule Castle" }));
  expect(castle.getByText("Zelda's Lullaby")).toBeTruthy();
  expect(castle.getByText("Round 3")).toBeTruthy();
  expect(sheet.queryByText("Megaton Hammer")).toBeNull();
  fireEvent.click(castle.getByRole("button", { name: /Courtyard/ }));
  expect(detail().getByText(/Hyrule Castle · Courtyard/)).toBeTruthy();
});

test("All Checks has the round, the star and the rule, then the filler", async () => {
  const sheet = open();
  await sheet.findByText("Round 4");
  fireEvent.click(tab("All Checks"));
  const row = sheet.getByText("Map").closest("tr") as HTMLElement;
  expect(within(row).getByText("2")).toBeTruthy();
  expect(within(row).getByLabelText("Way of the Hero")).toBeTruthy();
  expect(
    within(row).getByText("Fairy Slingshot and Megaton Hammer or Bomb Bag"),
  ).toBeTruthy();
  expect(sheet.getByText("Spirit Temple: Upper Chest")).toBeTruthy();
  fireEvent.change(sheet.getByPlaceholderText("Search areas and items"), {
    target: { value: "lost" },
  });
  expect(sheet.queryByText("Map")).toBeNull();
  expect(sheet.getByText("Stump")).toBeTruthy();
  fireEvent.click(sheet.getByText("Stump"));
  expect(
    detail().getByRole("button", { name: "Megaton Hammer (round 4)" }),
  ).toBeTruthy();
});

test("All Checks marks a check the opening gives", async () => {
  const given = seed();
  given.spots = given.spots.map((s) =>
    s.chest_name === "Grotto" ? { ...s, given: true } : s,
  );
  const sheet = open(given);
  await sheet.findByText("Round 4");
  fireEvent.click(tab("All Checks"));
  const row = sheet.getByText("Grotto").closest("tr") as HTMLElement;
  expect(within(row).getByText("(given at start)")).toBeTruthy();
  const map = sheet.getByText("Map").closest("tr") as HTMLElement;
  expect(within(map).queryByText("(given at start)")).toBeNull();
});

test("All Checks lists the checks left vanilla as impossible", async () => {
  const left = seed();
  left.spots = left.spots.map((s) =>
    s.chest_name === "Bridge" ? { ...s, impossible: true } : s,
  );
  const sheet = open(left);
  await sheet.findByText("Round 4");
  fireEvent.click(tab("All Checks"));
  expect(sheet.getByText("Left vanilla: impossible on this seed")).toBeTruthy();
  expect(sheet.getByText("Lost Woods: Bridge")).toBeTruthy();
  expect(sheet.queryByText("Lost Woods: Stump")).toBeNull();
});

test("a seed from before the logic fields shows only its checks, with a note", async () => {
  const sheet = open(oldSeed());
  await sheet.findByText(/predates/);
  expect(screen.queryByRole("button", { name: "Spheres" })).toBeNull();
  expect(sheet.getByText("Mido's House")).toBeTruthy();
  expect(sheet.getByText("6 of 6 checks")).toBeTruthy();
});

test("the tab, the hero filter and the search are kept for the next spoiler", async () => {
  const sheet = open();
  await sheet.findByText("Round 4");
  fireEvent.click(
    sheet.getByRole("checkbox", { name: "Way of the Hero Only" }),
  );
  fireEvent.click(tab("All Checks"));
  fireEvent.change(sheet.getByPlaceholderText("Search areas and items"), {
    target: { value: "bow" },
  });
  cleanup();

  const again = open();
  await again.findByRole("button", { name: "All Checks" });
  expect(tab("All Checks").getAttribute("aria-pressed")).toBe("true");
  expect(
    (again.getByPlaceholderText("Search areas and items") as HTMLInputElement)
      .value,
  ).toBe("bow");
  expect(useUi.getState().spoiler).toEqual({
    tab: "checks",
    heroOnly: true,
    query: "bow",
  });
});

test("a slow load for a seed no longer shown is dropped", async () => {
  const answers = new Map<number, (s: Spoiler) => void>();
  backend.load = (id) => new Promise((resolve) => answers.set(id, resolve));
  const view = render(<SpoilerSheet id={7} />, virtual);
  await vi.waitFor(() => expect(answers.has(7)).toBe(true));
  view.rerender(<SpoilerSheet id={8} />);
  await vi.waitFor(() => expect(answers.has(8)).toBe(true));
  await act(async () => answers.get(8)?.(seed()));
  await act(async () => answers.get(7)?.(oldSeed()));
  expect(screen.queryByText(/predates/)).toBeNull();
  expect(screen.getByRole("button", { name: "Spheres" })).toBeTruthy();
});

test("Entrances lists each shuffled door, and shows only when doors move", async () => {
  const door = (area: string, vanilla: string, dungeon: string) => ({
    id: vanilla,
    area,
    vanilla,
    dungeon,
    dungeon_name: dungeon,
  });
  await open().findByRole("button", { name: "All Checks" });
  expect(screen.queryByRole("button", { name: "Entrances" })).toBeNull();
  cleanup();
  const sheet = open({
    ...seed(),
    entrances: [
      door("Kokiri Forest", "Deku Tree", "Fire Temple"),
      door("Death Mountain Crater", "Fire Temple", "Deku Tree"),
    ],
  });
  fireEvent.click(await sheet.findByRole("button", { name: "Entrances" }));
  const list = within(sheet.getByRole("list", { name: "Entrances" }));
  const row = list.getByText("Kokiri Forest, Deku Tree door").closest("li");
  expect(within(row as HTMLElement).getByText("Fire Temple")).toBeTruthy();
  expect(
    list.getByText("Death Mountain Crater, Fire Temple door"),
  ).toBeTruthy();
});

test("a kept Entrances tab on a seed without doors presses All Checks", async () => {
  useUi.setPath("spoiler.tab", "entrances");
  await open().findByRole("button", { name: "All Checks" });
  expect(tab("All Checks").getAttribute("aria-pressed")).toBe("true");
});

test("moved dogs get a tab with each one's area", async () => {
  await open().findByRole("button", { name: "All Checks" });
  expect(screen.queryByRole("button", { name: "Dogs" })).toBeNull();
  cleanup();
  const sheet = open({
    ...seed(),
    dogs: [{ name: "Mochi", area: "Lake Hylia" }],
  });
  fireEvent.click(await sheet.findByRole("button", { name: "Dogs" }));
  const row = within(sheet.getByRole("list", { name: "Dogs" })).getByRole(
    "listitem",
  );
  expect(row.textContent).toBe("MochiLake Hylia");
});
