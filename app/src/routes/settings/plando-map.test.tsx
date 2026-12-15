import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { PlandoOptions } from "@/bindings";
import { pin, state } from "@/features/map-view/fixture";
import { type FullConfig, full } from "@/lib/config";
import { RequestProvider } from "@/lib/request-provider";
import { row } from "@/routes/checks/fixture";
import { PlandoMap } from "@/routes/settings/plando-map";
import { useConfig } from "@/stores/config";
import { toggleDef } from "@/test/fixtures";

const GROTTO = vi.hoisted(() => "FakeField_Child#h");

const setConfig = vi.fn((_c: FullConfig) =>
  Promise.resolve({ status: "ok", data: [] }),
);

vi.mock("@/bindings", () => ({
  commands: {
    mapState: () =>
      Promise.resolve({
        status: "ok",
        data: state({
          id: null,
          pins: [],
          grottos: [{ id: GROTTO, map: "FakeField_Child", at: [80, 0, 60] }],
        }),
      }),
    plandoPins: () =>
      Promise.resolve({
        status: "ok",
        data: {
          spots: ["1", "2", "3"].map((h) => row(h, "Fake Field", "Chest").spot),
          pins: [
            pin("1", "FakeField_Child", 10, 10),
            // Far and Gift are in a grotto whose mouth is elsewhere.
            pin("2", "FakeField_Child", 50, 50, null, GROTTO),
            pin("3", "FakeField_Child", 30, 30, null, GROTTO),
          ],
        },
      }),
    setConfig: (c: FullConfig) => setConfig(c),
  },
  events: {},
}));

const check = (hash: string, place: string, needs: string | null = null) => ({
  hash,
  area: "Fake Field",
  place,
  name: null,
  vanilla: "Green Rupee",
  needs,
});

const OPTIONS: PlandoOptions = {
  checks: [
    check("1", "Near"),
    check("2", "Far"),
    check("3", "Gift", "npc-gifts"),
    check("4", "Hidden"),
  ],
  items: [
    {
      actor: "Item_A",
      name: "Progressive Hookshot",
      levels: ["Hookshot", "Longshot"],
      got: { kind: "item", icon: "Hookshot", glyph: "hookshot" },
      section: "Inventory",
    },
    { actor: "Item_B", name: "Bombs", levels: [], got: null, section: null },
  ],
  outside: [
    {
      item: {
        actor: "Item_C",
        name: "Hover Boots",
        levels: [],
        got: { kind: "item", icon: "HoverBoots", glyph: "hover-boots" },
        section: "Equipment",
      },
      why: "started",
    },
  ],
  error: null,
};

afterEach(() => {
  cleanup();
  setConfig.mockClear();
});

/** The map on Fake Field, with check 1 pinned to the Hookshot. */
async function open() {
  useConfig.setPath("schema", [
    toggleDef("npc-gifts", { group: "Shuffles", label: "NPC gifts" }),
  ]);
  const config = full({ place: { 1: "Item_A" } });
  useConfig.setPath("config", config);
  render(
    <RequestProvider>
      <PlandoMap plando={config.place} options={OPTIONS} />
    </RequestProvider>,
  );
  await screen.findByRole("img", { name: "World map" });
  fireEvent.click(screen.getByRole("button", { name: "Fake Field" }));
  await screen.findByRole("img", { name: "Map of Fake Field" });
}

const pinOf = (name: string) =>
  screen.getByRole("button", { name: new RegExp(`^${name},`) });
const saved = () => setConfig.mock.lastCall?.[0];

test("pins draw the draft, and a check off the map is counted", async () => {
  await open();
  expect(pinOf("Near").getAttribute("aria-label")).toContain("Hookshot");
  expect(pinOf("Far")).toBeTruthy();
  expect(pinOf("Gift")).toBeTruthy();
  expect(screen.getByText(/1 check aren't on the map/)).toBeTruthy();
});

test("a grotto's checks fan round its mouth", async () => {
  await open();
  const discs = ["Far", "Gift"].map((n) => pinOf(n).querySelector("circle"));
  const [a, b] = discs.map(
    (c) =>
      [Number(c?.getAttribute("cx")), Number(c?.getAttribute("cy"))] as const,
  ) as [readonly [number, number], readonly [number, number]];
  for (const [x, z] of [a, b]) {
    const off = Math.hypot(x - 80, z - 60);
    expect(off).toBeGreaterThan(0);
    expect(off).toBeLessThan(15);
  }
  const r = Number(discs[0]?.getAttribute("r"));
  expect(Math.hypot(a[0] - b[0], a[1] - b[1])).toBeGreaterThan(2 * r - 1e-6);
});

test("a free check's card pins the item picked", async () => {
  await open();
  fireEvent.click(pinOf("Far"));
  const card = await screen.findByRole("dialog", { name: "Plando check" });
  expect(within(card).getByText("Far")).toBeTruthy();
  fireEvent.change(within(card).getByLabelText("Item"), {
    target: { value: "Bombs" },
  });
  fireEvent.click(within(card).getByRole("button", { name: "Pin" }));
  await waitFor(() =>
    expect(saved()?.place).toEqual({ 1: "Item_A", 2: "Item_B" }),
  );
});

test("a pinned check's card shows its item and unpins it", async () => {
  await open();
  fireEvent.click(pinOf("Near"));
  const card = await screen.findByRole("dialog", { name: "Plando check" });
  expect((within(card).getByLabelText("Item") as HTMLInputElement).value).toBe(
    "Progressive Hookshot",
  );
  fireEvent.click(within(card).getByRole("button", { name: "Unpin" }));
  await waitFor(() => expect(saved()?.place).toEqual({}));
});

test("a check the settings don't deal offers its setting", async () => {
  await open();
  fireEvent.click(pinOf("Gift"));
  const card = await screen.findByRole("dialog", { name: "Plando check" });
  fireEvent.click(
    within(card).getByRole("button", { name: "Turn on NPC gifts" }),
  );
  await waitFor(() => expect(saved()?.settings["npc-gifts"]).toBe(true));
});

const drawer = () => screen.getByRole("complementary", { name: "Items" });

test("an item picked in the drawer pins every check clicked", async () => {
  await open();
  fireEvent.click(within(drawer()).getByRole("button", { name: "Bombs" }));
  expect(within(drawer()).getByText(/^Pinning/).textContent).toBe(
    "Pinning Bombs",
  );
  fireEvent.click(pinOf("Far"));
  await waitFor(() =>
    expect(saved()?.place).toEqual({ 1: "Item_A", 2: "Item_B" }),
  );
  expect(screen.queryByRole("dialog", { name: "Plando check" })).toBeNull();
});

test("the drawer's item frees a check that holds it, and Escape puts it down", async () => {
  await open();
  fireEvent.click(
    within(drawer()).getByRole("button", { name: "Progressive Hookshot" }),
  );
  fireEvent.click(pinOf("Near"));
  await waitFor(() => expect(saved()?.place).toEqual({}));
  fireEvent.keyDown(window, { key: "Escape" });
  fireEvent.click(pinOf("Far"));
  expect(
    await screen.findByRole("dialog", { name: "Plando check" }),
  ).toBeTruthy();
});

test("the drawer's search finds a progressive line by any level", async () => {
  await open();
  fireEvent.change(within(drawer()).getByLabelText("Search items"), {
    target: { value: "long" },
  });
  expect(
    within(drawer()).getByRole("button", { name: "Progressive Hookshot" }),
  ).toBeTruthy();
  expect(within(drawer()).queryByRole("button", { name: "Bombs" })).toBeNull();
});

test("an item outside the pool is greyed and can't be picked", async () => {
  await open();
  const boots = within(drawer()).getByRole("button", { name: "Hover Boots" });
  expect(boots.getAttribute("aria-disabled")).toBe("true");
  expect(within(drawer()).getByText(/You start with 1/)).toBeTruthy();
  fireEvent.click(boots);
  fireEvent.click(pinOf("Far"));
  expect(
    await screen.findByRole("dialog", { name: "Plando check" }),
  ).toBeTruthy();
  expect(setConfig).not.toHaveBeenCalled();
});

test("the drawer groups items as the Items page does, pickups last", async () => {
  await open();
  const headings = within(drawer())
    .getAllByRole("heading")
    .map((h) => h.textContent);
  expect(headings).toEqual(["Items", "Equipment", "Rupees, ammo and refills"]);
  const equipment = within(drawer()).getByRole("region", { name: "Equipment" });
  expect(
    within(equipment).getByRole("button", { name: "Hover Boots" }),
  ).toBeTruthy();
});

test("a picked check's card goes with its pin when the level changes, and comes back with it", async () => {
  await open();
  fireEvent.click(pinOf("Far"));
  await screen.findByRole("dialog", { name: "Plando check" });
  fireEvent.click(
    screen.getByRole("button", { name: "Back to the world map" }),
  );
  await waitFor(() =>
    expect(screen.queryByRole("dialog", { name: "Plando check" })).toBeNull(),
  );
  fireEvent.click(screen.getByRole("button", { name: "Fake Field" }));
  expect(
    await screen.findByRole("dialog", { name: "Plando check" }),
  ).toBeTruthy();
});
